import http from 'node:http';

const PORT = Number(process.env.PORT || 3000);
const HOST = '0.0.0.0';

const HTML = `<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>桌面便签 (ZenNotes)</title>
  <meta name="description" content="轻量桌面便签工具，支持文本便签、待办清单、文字染色与荧光笔标记、多主题、透明度和 JSON 备份导出。" />
  <meta property="og:title" content="桌面便签 (ZenNotes)" />
  <meta property="og:description" content="轻量桌面便签工具，支持文本便签、待办清单、文字染色与荧光笔标记、多主题、透明度和 JSON 备份导出。" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500&family=Plus+Jakarta+Sans:wght@400;500;600;700&display=swap" rel="stylesheet" />
  <style>
    :root {
      --canvas: #0d1015;
      --surface: #141820;
      --surface-subtle: #1a1f29;
      --line: #252b37;
      --ink: #f1f5f9;
      --ink-muted: #94a3b8;
      --accent: #eab308;
      --accent-ink: #111318;
      --radius-md: 10px;
      --radius-sm: 6px;
    }

    * { box-sizing: border-box; }

    html, body {
      margin: 0;
      padding: 0;
      min-height: 100%;
      background: var(--canvas);
      color: var(--ink);
      font-family: "Plus Jakarta Sans", "Microsoft YaHei UI", "PingFang SC", system-ui, sans-serif;
      font-size: 14px;
      line-height: 1.55;
      -webkit-font-smoothing: antialiased;
    }

    .topbar {
      position: sticky;
      top: 0;
      z-index: 20;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 32px;
      height: 56px;
      padding: 0 28px;
      background: rgba(13, 16, 21, 0.92);
      backdrop-filter: blur(10px);
      border-bottom: 1px solid var(--line);
    }

    .brand {
      font-size: 16px;
      font-weight: 700;
      letter-spacing: -0.01em;
      color: var(--ink);
      text-decoration: none;
      white-space: nowrap;
      flex-shrink: 0;
    }

    .nav {
      display: flex;
      align-items: center;
      gap: 24px;
    }

    .nav a {
      color: var(--ink-muted);
      text-decoration: none;
      font-size: 13px;
      font-weight: 500;
      white-space: nowrap;
      flex-shrink: 0;
      transition: color 160ms ease;
    }

    .nav a:hover {
      color: var(--ink);
      text-decoration: underline;
      text-underline-offset: 6px;
    }

    .btn-primary {
      appearance: none;
      border: 0;
      background: var(--accent);
      color: var(--accent-ink);
      font-family: inherit;
      font-size: 13px;
      font-weight: 600;
      padding: 8px 16px;
      border-radius: var(--radius-sm);
      cursor: pointer;
      white-space: nowrap;
      flex-shrink: 0;
      transition: opacity 150ms ease, transform 150ms ease;
    }

    .btn-primary:hover { opacity: 0.92; }
    .btn-primary:active { transform: scale(0.98); }

    .btn-ghost {
      appearance: none;
      border: 1px solid var(--line);
      background: transparent;
      color: var(--ink);
      font-family: inherit;
      font-size: 12px;
      font-weight: 500;
      padding: 6px 12px;
      border-radius: var(--radius-sm);
      cursor: pointer;
      white-space: nowrap;
      transition: background 150ms ease, border-color 150ms ease;
    }

    .btn-ghost:hover {
      background: var(--surface-subtle);
      border-color: #363f50;
    }

    .btn-ghost[aria-pressed="true"] {
      background: rgba(234, 179, 8, 0.14);
      border-color: var(--accent);
      color: var(--accent);
    }

    .page {
      max-width: 1360px;
      margin: 0 auto;
      padding: 28px 28px 56px;
    }

    .workspace {
      display: grid;
      grid-template-columns: minmax(0, 1fr) 380px;
      gap: 24px;
      align-items: stretch;
    }

    .stage-wrap {
      display: flex;
      flex-direction: column;
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: var(--radius-md);
      overflow: hidden;
    }

    .stage-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      padding: 14px 20px;
      border-bottom: 1px solid var(--line);
    }

    .stage-title {
      margin: 0;
      font-size: 15px;
      font-weight: 600;
      color: var(--ink);
    }

    .stage-meta {
      font-size: 12px;
      color: var(--ink-muted);
      font-variant-numeric: tabular-nums;
      white-space: nowrap;
    }

    .desktop-canvas {
      position: relative;
      flex: 1;
      min-height: 440px;
      padding: 40px 28px;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 20px;
      background-color: #0b0e14;
      background-image: radial-gradient(rgba(148, 163, 184, 0.14) 1px, transparent 1px);
      background-size: 22px 22px;
    }

    /* Native Win11 sticky note visual replica */
    .sticky-note {
      width: 480px;
      max-width: 100%;
      border-radius: 10px;
      overflow: hidden;
      box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55), 0 2px 8px rgba(0, 0, 0, 0.35);
      transition: opacity 160ms ease, width 180ms ease;
    }

    .sticky-note.is-card {
      width: 340px;
    }

    .sticky-header {
      height: 36px;
      padding: 0 8px 0 12px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      user-select: none;
    }

    .sticky-title-wrap {
      min-width: 0;
      flex: 1;
      display: flex;
      align-items: center;
    }

    .sticky-title {
      font-size: 13px;
      font-weight: 600;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      cursor: text;
    }

    .sticky-title-input {
      width: 100%;
      border: 0;
      outline: none;
      background: transparent;
      font: inherit;
      font-size: 13px;
      font-weight: 600;
      padding: 2px 0;
    }

    .sticky-stats {
      font-size: 11.5px;
      font-weight: 600;
      font-variant-numeric: tabular-nums;
      white-space: nowrap;
      flex-shrink: 0;
      margin-right: 2px;
    }

    .sticky-actions {
      display: flex;
      align-items: center;
      gap: 2px;
      flex-shrink: 0;
    }

    .sticky-btn {
      appearance: none;
      border: 0;
      background: transparent;
      font-family: inherit;
      font-size: 11.5px;
      height: 24px;
      min-width: 24px;
      padding: 0 5px;
      border-radius: 5px;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      white-space: nowrap;
      transition: background 120ms ease, opacity 120ms ease;
    }

    .sticky-btn:hover:not(:disabled) {
      background: rgba(255, 255, 255, 0.12);
    }

    .sticky-btn:disabled {
      opacity: 0.4;
      cursor: default;
    }

    .sticky-body {
      padding: 10px 12px 14px;
      min-height: 152px;
      position: relative;
    }

    .sticky-note.is-card .sticky-body {
      min-height: 215px;
    }

    .todo-list {
      list-style: none;
      margin: 0;
      padding: 0;
      display: flex;
      flex-direction: column;
      gap: 2px;
      max-height: 210px;
      overflow-y: auto;
    }

    .todo-row {
      display: flex;
      align-items: center;
      gap: 9px;
      min-height: 28px;
      padding: 2px 4px;
      border-radius: 5px;
      transition: background 120ms ease;
    }

    .todo-row:hover {
      background: rgba(255, 255, 255, 0.05);
    }

    .todo-check {
      width: 15px;
      height: 15px;
      border-radius: 3px;
      border: 1.5px solid currentColor;
      background: transparent;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      flex-shrink: 0;
      cursor: pointer;
      padding: 0;
      font-size: 10px;
      line-height: 1;
      transition: border-color 120ms ease, background 120ms ease;
    }

    .todo-text-wrap {
      flex: 1;
      min-width: 0;
      display: flex;
      align-items: center;
    }

    .todo-text {
      font-size: 12.5px;
      line-height: 1.4;
      padding: 1px 5px;
      margin-left: -5px;
      border-radius: 5px;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      cursor: text;
    }

    .todo-text.is-done {
      text-decoration: line-through;
    }

    .todo-edit-input {
      width: 100%;
      border: 0;
      outline: none;
      background: transparent;
      font: inherit;
      font-size: 12.5px;
      padding: 0;
    }

    .todo-del {
      appearance: none;
      border: 0;
      background: transparent;
      color: #f43f5e;
      font-size: 14px;
      width: 20px;
      height: 20px;
      border-radius: 4px;
      cursor: pointer;
      opacity: 0;
      flex-shrink: 0;
      transition: opacity 120ms ease;
    }

    .todo-row:hover .todo-del { opacity: 0.9; }

    .todo-add-row {
      margin-top: 4px;
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 2px 4px;
    }

    .todo-add-input {
      flex: 1;
      border: 0;
      outline: none;
      background: transparent;
      font: inherit;
      font-size: 12.5px;
      padding: 3px 0;
    }

    .note-textarea {
      width: 100%;
      height: 152px;
      overflow-y: auto;
      resize: none;
      border: 0;
      outline: none;
      background: transparent;
      font-family: "Microsoft YaHei UI", "Plus Jakarta Sans", sans-serif;
      line-height: 1.65;
      scrollbar-width: thin;
      scrollbar-color: rgba(148, 163, 184, 0.35) transparent;
    }

    .sticky-note.is-card .note-textarea {
      height: 215px;
    }

    .table-wrap {
      display: flex;
      flex-direction: column;
      gap: 6px;
    }

    .table-scroll {
      max-height: 176px;
      overflow-y: auto;
      border-radius: 5px;
      scrollbar-width: thin;
      scrollbar-color: rgba(148, 163, 184, 0.35) transparent;
    }

    .sticky-note.is-card .table-scroll {
      max-height: 224px;
    }

    .sticky-table {
      width: 100%;
      border-collapse: collapse;
      table-layout: fixed;
      font-size: 12px;
    }

    .sticky-table th,
    .sticky-table td {
      position: relative;
      height: 27px;
      padding: 0 7px;
      text-align: left;
      vertical-align: middle;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      cursor: text;
      user-select: none;
    }

    .sticky-table thead th {
      position: sticky;
      top: 0;
      z-index: 2;
      font-weight: 600;
    }

    .table-cell-input {
      width: 100%;
      height: 23px;
      border: 0;
      outline: none;
      background: transparent;
      font: inherit;
      padding: 0;
    }

    .col-resizer {
      position: absolute;
      top: 0;
      right: -3px;
      width: 6px;
      height: 100%;
      cursor: col-resize;
      z-index: 3;
    }

    .col-resizer:hover::after {
      content: "";
      position: absolute;
      top: 0;
      bottom: 0;
      left: 2px;
      width: 2px;
      background: var(--accent);
    }

    .table-footer {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding-top: 2px;
    }

    .table-footer-left {
      display: flex;
      align-items: center;
      gap: 6px;
    }

    .table-action-btn {
      appearance: none;
      border: 0;
      background: transparent;
      font-family: inherit;
      font-size: 11.5px;
      padding: 3px 8px;
      border-radius: 5px;
      cursor: pointer;
      transition: background 120ms ease, color 120ms ease;
    }

    .table-action-btn:hover:not(:disabled) {
      background: rgba(234, 179, 8, 0.14);
    }

    .table-action-btn:disabled {
      opacity: 0.4;
      cursor: default;
    }

    .stage-hint {
      font-size: 12px;
      color: var(--ink-muted);
      text-align: center;
    }

    /* Right Inspector */
    .inspector {
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: var(--radius-md);
      padding: 20px;
      display: flex;
      flex-direction: column;
      gap: 18px;
    }

    .section-label {
      font-size: 12px;
      font-weight: 600;
      color: var(--ink-muted);
      margin: 0 0 8px;
    }

    .theme-grid {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 6px;
    }

    .theme-btn {
      appearance: none;
      border: 1px solid var(--line);
      background: var(--surface-subtle);
      color: var(--ink);
      font-family: inherit;
      font-size: 12px;
      padding: 7px 8px;
      border-radius: var(--radius-sm);
      cursor: pointer;
      display: flex;
      align-items: center;
      gap: 7px;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      transition: border-color 140ms ease;
    }

    .theme-btn[aria-pressed="true"] {
      border-color: var(--accent);
      background: rgba(234, 179, 8, 0.1);
    }

    .swatch {
      width: 12px;
      height: 12px;
      border-radius: 3px;
      flex-shrink: 0;
      border: 1px solid rgba(255, 255, 255, 0.25);
    }

    .divider {
      height: 1px;
      background: var(--line);
      margin: 0;
      border: 0;
    }

    .control-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      min-height: 32px;
    }

    .control-name {
      font-size: 13px;
      color: var(--ink);
      white-space: nowrap;
    }

    .control-group {
      display: flex;
      align-items: center;
      gap: 6px;
      flex-wrap: wrap;
      justify-content: flex-end;
    }

    .color-input {
      width: 28px;
      height: 26px;
      padding: 0;
      border: 1px solid var(--line);
      border-radius: 5px;
      background: transparent;
      cursor: pointer;
    }

    .segmented {
      display: inline-flex;
      background: var(--surface-subtle);
      padding: 3px;
      border-radius: var(--radius-sm);
      border: 1px solid var(--line);
      gap: 2px;
    }

    .segmented button {
      appearance: none;
      border: 0;
      background: transparent;
      color: var(--ink-muted);
      font-family: inherit;
      font-size: 12px;
      font-weight: 500;
      padding: 5px 10px;
      border-radius: 4px;
      cursor: pointer;
      white-space: nowrap;
    }

    .segmented button[aria-pressed="true"] {
      background: #252c3a;
      color: var(--ink);
    }

    .json-box {
      margin: 0;
      padding: 12px;
      border-radius: var(--radius-sm);
      background: #0b0e14;
      border: 1px solid var(--line);
      color: #cbd5e1;
      font-family: "JetBrains Mono", ui-monospace, monospace;
      font-size: 11.5px;
      line-height: 1.5;
      max-height: 210px;
      overflow: auto;
      font-variant-numeric: tabular-nums;
    }

    .reference-grid {
      margin-top: 24px;
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 24px;
    }

    .ref-panel {
      background: var(--surface);
      border: 1px solid var(--line);
      border-radius: var(--radius-md);
      padding: 20px;
    }

    .ref-panel h2 {
      margin: 0 0 14px;
      font-size: 15px;
      font-weight: 600;
    }

    .shortcut-table {
      width: 100%;
      border-collapse: collapse;
    }

    .shortcut-table td {
      padding: 8px 0;
      border-bottom: 1px solid var(--line);
      font-size: 13px;
    }

    .shortcut-table tr:last-child td { border-bottom: 0; }

    .shortcut-table td:first-child {
      font-family: "JetBrains Mono", ui-monospace, monospace;
      font-size: 12px;
      color: var(--accent);
      width: 170px;
      white-space: nowrap;
    }

    .cmd-block {
      margin: 0 0 12px;
      padding: 12px 14px;
      border-radius: var(--radius-sm);
      background: #0b0e14;
      border: 1px solid var(--line);
      font-family: "JetBrains Mono", ui-monospace, monospace;
      font-size: 12px;
      color: #e2e8f0;
      line-height: 1.7;
      overflow-x: auto;
    }

    .ref-note {
      margin: 0;
      font-size: 12.5px;
      color: var(--ink-muted);
    }

    @media (max-width: 1024px) {
      .workspace, .reference-grid {
        grid-template-columns: 1fr;
      }
    }
  </style>
</head>
<body>
  <header class="topbar">
    <a class="brand" href="#preview">桌面便签 ZenNotes</a>
    <nav class="nav" aria-label="主导航">
      <a href="#preview">实时预览</a>
      <a href="#appearance">外观配色</a>
      <a href="#shortcuts">快捷键与构建</a>
    </nav>
    <button id="resetDemoBtn" class="btn-primary" type="button">重置示例便签</button>
  </header>

  <main class="page">
    <section id="preview" class="workspace">
      <div class="stage-wrap">
        <div class="stage-head">
          <h1 class="stage-title">纯 Rust 原生 Windows 便签交互预览</h1>
          <span id="stageMeta" class="stage-meta">Schema v2 · 9.5pt · 90% 不透明度</span>
        </div>

        <div class="desktop-canvas">
          <article id="stickyNote" class="sticky-note" aria-label="便签预览窗口">
            <div id="stickyHeader" class="sticky-header">
              <div class="sticky-title-wrap">
                <span id="stickyTitle" class="sticky-title" title="双击修改标题">今日专注</span>
              </div>
              <span id="stickyStats" class="sticky-stats"></span>
              <div class="sticky-actions">
                <button id="btnAddTodo" class="sticky-btn" type="button" title="添加新待办事项">+</button>
                <button id="btnCollapse" class="sticky-btn" type="button" title="收起为标题条">▾</button>
                <button id="btnVariant" class="sticky-btn" type="button" title="切换长条 / 卡片">长条</button>
                <button id="btnLock" class="sticky-btn" type="button" title="锁定 / 解锁防误触">开</button>
                <button id="btnPin" class="sticky-btn" type="button" title="置顶 / 取消置顶">顶</button>
              </div>
            </div>
            <div id="stickyBody" class="sticky-body"></div>
          </article>

          <p class="stage-hint">
            支持双击标题改名、待办勾选/编辑、文本 Ctrl + 滚轮缩放，以及轻量表格单元格点击编辑、Tab/Enter 跳格与列宽拖拽。
          </p>
        </div>
      </div>

      <aside id="appearance" class="inspector" aria-label="外观配色控制面板">
        <div>
          <p class="section-label">便签模式与形态</p>
          <div class="control-row">
            <div class="segmented" role="group" aria-label="内容模式">
              <button id="modeTodoBtn" type="button" aria-pressed="true">待办清单</button>
              <button id="modeTextBtn" type="button" aria-pressed="false">纯文本记事</button>
              <button id="modeTableBtn" type="button" aria-pressed="false">轻量表格</button>
            </div>
            <button id="clearDoneBtn" class="btn-ghost" type="button">清理已完成</button>
          </div>
        </div>

        <hr class="divider" />

        <div>
          <p class="section-label">内置色彩主题（9 套）</p>
          <div id="themeGrid" class="theme-grid"></div>
        </div>

        <hr class="divider" />

        <div style="display:flex;flex-direction:column;gap:8px;">
          <div class="control-row" style="min-height:auto;margin-bottom:2px;">
            <p class="section-label" style="margin:0;">独立自定义外观颜色</p>
            <button id="resetColorsBtn" class="btn-ghost" type="button">恢复默认配色</button>
          </div>

          <div class="control-row">
            <span class="control-name">边框颜色</span>
            <div class="control-group">
              <input id="borderColorPicker" class="color-input" type="color" aria-label="选择边框颜色" />
              <button id="borderNoneBtn" class="btn-ghost" type="button" aria-pressed="false">无边框</button>
              <button id="borderDefaultBtn" class="btn-ghost" type="button">默认</button>
            </div>
          </div>

          <div class="control-row">
            <span class="control-name">背景颜色</span>
            <div class="control-group">
              <input id="bgColorPicker" class="color-input" type="color" aria-label="选择背景颜色" />
              <button id="bgDefaultBtn" class="btn-ghost" type="button">默认</button>
            </div>
          </div>

          <div class="control-row">
            <span class="control-name">标题栏颜色</span>
            <div class="control-group">
              <input id="headerColorPicker" class="color-input" type="color" aria-label="选择标题栏颜色" />
              <button id="headerMatchBgBtn" class="btn-ghost" type="button" aria-pressed="false">与背景同色</button>
              <button id="headerDefaultBtn" class="btn-ghost" type="button">自动</button>
            </div>
          </div>

          <div class="control-row">
            <span class="control-name">默认文字色</span>
            <div class="control-group">
              <input id="textColorPicker" class="color-input" type="color" aria-label="选择默认文字颜色" />
              <button id="textDefaultBtn" class="btn-ghost" type="button">自动</button>
            </div>
          </div>

          <div class="control-row">
            <span class="control-name">强调色</span>
            <div class="control-group">
              <input id="accentColorPicker" class="color-input" type="color" aria-label="选择强调色" />
              <button id="accentDefaultBtn" class="btn-ghost" type="button">默认</button>
            </div>
          </div>

          <div class="control-row">
            <span class="control-name">窗口透明度</span>
            <div id="opacityGroup" class="segmented" role="group" aria-label="透明度"></div>
          </div>
        </div>

        <hr class="divider" />

        <div>
          <div class="control-row" style="min-height:auto;margin-bottom:8px;">
            <p class="section-label" style="margin:0;">Schema v2 持久化预览 (notes.json)</p>
            <button id="copyJsonBtn" class="btn-ghost" type="button">复制 JSON</button>
          </div>
          <pre id="jsonPreview" class="json-box"></pre>
        </div>
      </aside>
    </section>

    <section id="shortcuts" class="reference-grid">
      <div class="ref-panel">
        <h2>Windows 原生快捷键</h2>
        <table class="shortcut-table">
          <tbody>
            <tr><td>Ctrl + Alt + N</td><td>全局新建长条便签</td></tr>
            <tr><td>Ctrl + Alt + L</td><td>全局一键锁定 / 解锁全部便签</td></tr>
            <tr><td>Ctrl + Alt + H</td><td>全局显示 / 隐藏全部便签</td></tr>
            <tr><td>Ctrl + Shift + H</td><td>文本便签中为选中内容切换荧光高亮</td></tr>
            <tr><td>Ctrl + 滚轮</td><td>文本便签按 0.5pt 缩放字号（7.5–20pt）</td></tr>
            <tr><td>Ctrl + 0</td><td>文本便签恢复默认字号（9.5pt）</td></tr>
            <tr><td>Tab / Enter</td><td>轻量表格模式快速跳格与末尾自动增行</td></tr>
            <tr><td>Ctrl + V (表格)</td><td>粘贴 Excel / TSV 多行多列自动填充</td></tr>
          </tbody>
        </table>
      </div>

      <div class="ref-panel">
        <h2>Windows 本地编译与自动构建</h2>
        <pre class="cmd-block">cargo test
cargo clippy --all-targets
cargo build --release</pre>
        <p class="ref-note">
          本仓库核心应用为纯 Rust 原生 Win32 程序（Cargo.toml + src/），推送到 GitHub 后会通过 .github/workflows/build-exe.yml 在 windows-latest 上自动编译并上传单文件「桌面便签.exe」。
        </p>
      </div>
    </section>
  </main>

  <script>
    const THEMES = [
      { key: 'dark-gold', name: '黑金黑曜石', background: '#18181C', header: '#24242A', border: '#EAB308', text: '#F4F4F5', subText: '#EAB308', accent: '#EAB308' },
      { key: 'dark-cyan', name: '深空冰蓝', background: '#0F172A', header: '#1E293B', border: '#38BDF8', text: '#F8FAFC', subText: '#94A3B8', accent: '#0EA5E9' },
      { key: 'dark-emerald', name: '极光绿', background: '#0F211B', header: '#163329', border: '#34D399', text: '#F0FDF4', subText: '#86EFAC', accent: '#10B981' },
      { key: 'dark-purple', name: '赛博魅紫', background: '#1A142E', header: '#291E48', border: '#C084FC', text: '#FAF5FF', subText: '#D8B4FE', accent: '#A855F7' },
      { key: 'dark', name: '纯粹黑曜石', background: '#1C1C1E', header: '#2C2C30', border: '#71717A', text: '#F4F4F5', subText: '#A1A1AA', accent: '#818CF8' },
      { key: 'yellow', name: '日光暖黄', background: '#FEF9C3', header: '#FEF08A', border: '#FACC15', text: '#713F12', subText: '#92400E', accent: '#D97706' },
      { key: 'green', name: '薄荷淡绿', background: '#DCFCE7', header: '#BBF7D0', border: '#86EFAC', text: '#14532D', subText: '#166534', accent: '#10B981' },
      { key: 'blue', name: '浅天清蓝', background: '#E0F2FE', header: '#BAE6FD', border: '#7DD3FC', text: '#0C4A6E', subText: '#075985', accent: '#0EA5E9' },
      { key: 'pink', name: '樱花浅粉', background: '#FFE4E6', header: '#FECDD3', border: '#FDA4AF', text: '#881337', subText: '#9F1239', accent: '#F43F5E' }
    ];

    const OPACITIES = [1.0, 0.9, 0.8, 0.65, 0.5];

    function hexToRgb(hex) {
      const m = /^#([0-9a-f]{6})$/i.exec(hex || '');
      if (!m) return null;
      return {
        r: parseInt(m[1].slice(0, 2), 16),
        g: parseInt(m[1].slice(2, 4), 16),
        b: parseInt(m[1].slice(4, 6), 16)
      };
    }

    function rgbToHex({ r, g, b }) {
      return '#' + [r, g, b].map(v => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0')).join('').toUpperCase();
    }

    function isLight(hex) {
      const c = hexToRgb(hex);
      if (!c) return false;
      return c.r * 0.299 + c.g * 0.587 + c.b * 0.114 > 150;
    }

    function blend(hexA, hexB, t) {
      const a = hexToRgb(hexA), b = hexToRgb(hexB);
      if (!a || !b) return hexA;
      return rgbToHex({
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t
      });
    }

    function contrastingText(surface, preferred) {
      if (isLight(surface) === isLight(preferred)) {
        return isLight(surface) ? '#18181B' : '#F4F4F5';
      }
      return preferred;
    }

    function resolveTheme(note) {
      const base = THEMES.find(t => t.key === note.color) || THEMES[0];
      const t = { ...base };
      const baseLight = isLight(t.background);

      if (note.backgroundColor) {
        t.background = note.backgroundColor;
        if (!note.headerColor) {
          t.header = isLight(t.background)
            ? blend(t.background, '#000000', 0.06)
            : blend(t.background, '#FFFFFF', 0.07);
        }
        if (!note.textColor && isLight(t.background) !== baseLight) {
          t.text = isLight(t.background) ? '#18181B' : '#F4F4F5';
          t.subText = isLight(t.background) ? '#64748B' : '#A1A1AA';
        }
      }
      if (note.headerColor) t.header = note.headerColor;

      let showBorder = true;
      if (note.borderColor === 'none') {
        showBorder = false;
      } else if (note.borderColor) {
        t.border = note.borderColor;
      }

      if (note.textColor) {
        t.text = note.textColor;
        t.subText = blend(t.text, t.background, 0.35);
      }
      if (note.accentColor) t.accent = note.accentColor;

      return { theme: t, showBorder };
    }

    function createInitialNote() {
      return {
        id: 'note_preview_1',
        title: '今日专注',
        type: 'todo',
        variant: 'strip',
        color: 'dark-gold',
        opacity: 0.9,
        isLocked: false,
        isPinned: true,
        isCollapsed: false,
        fontSize: 9.5,
        backgroundColor: null,
        headerColor: null,
        borderColor: null,
        textColor: null,
        accentColor: null,
        content: '选中文字右键可改色或荧光标记（Ctrl+Shift+H），Ctrl+滚轮可缩放字号。\\n全局快捷键：Ctrl+Alt+N 新建，Ctrl+Alt+L 全锁，Ctrl+Alt+H 显隐全部。',
        todos: [
          { id: 't1', text: '黑金黑曜石主题：原生 Win11 DWM 圆角与细边框', completed: true, color: null, highlight: null },
          { id: 't2', text: '支持独立自定义边框、背景、标题栏、文字与强调色', completed: false, color: null, highlight: '#00E5FF' },
          { id: 't3', text: '双击标题或待办文字直接行内编辑', completed: false, color: null, highlight: null }
        ],
        table: {
          hasHeader: true,
          rows: [
            [{ text: '项目', color: null, highlight: null }, { text: '状态', color: null, highlight: null }, { text: '备注', color: null, highlight: null }],
            [{ text: '首页改版', color: null, highlight: null }, { text: '进行中', color: null, highlight: '#FFE066' }, { text: '周五评审', color: null, highlight: null }],
            [{ text: '接口联调', color: null, highlight: null }, { text: '已完成', color: '#22C55E', highlight: null }, { text: '已回归测试', color: null, highlight: null }]
          ],
          colWeights: [1.1, 0.85, 1.25]
        }
      };
    }

    let note = createInitialNote();
    let editingTitle = false;
    let editingTodoId = null;
    let editingCell = null; // { r, c }

    const $ = id => document.getElementById(id);

    function pasteTsvIntoTable(startRow, startCol, raw) {
      const cleaned = raw.replace(/\\r\\n/g, '\\n').replace(/\\r/g, '\\n');
      const lines = cleaned.split('\\n');
      while (lines.length > 1 && lines[lines.length - 1] === '') lines.pop();
      if (!lines.length) return;
      const parsed = lines.map(l => l.split('\\t'));
      const maxCols = Math.max(...parsed.map(r => r.length));
      if (!maxCols) return;
      const t = note.table;
      const targetCols = Math.min(12, Math.max(t.rows[0].length, startCol + maxCols));
      const targetRows = Math.min(50, Math.max(t.rows.length, startRow + parsed.length));
      while (t.rows[0].length < targetCols) {
        t.rows.forEach(row => row.push({ text: '', color: null, highlight: null }));
        t.colWeights.push(1.0);
      }
      while (t.rows.length < targetRows) {
        t.rows.push(Array.from({ length: targetCols }, () => ({ text: '', color: null, highlight: null })));
      }
      parsed.forEach((pRow, dr) => {
        const r = startRow + dr;
        if (r >= t.rows.length) return;
        pRow.forEach((val, dc) => {
          const c = startCol + dc;
          if (c >= t.rows[r].length) return;
          t.rows[r][c].text = val.trim();
        });
      });
    }

    function tableToTsv(t) {
      return t.rows.map(row => row.map(c => c.text.replace(/[\\t\\r\\n]/g, ' ')).join('\\t')).join('\\r\\n');
    }

    function render() {
      const { theme, showBorder } = resolveTheme(note);
      const headerFg = contrastingText(theme.header, theme.text);
      const el = $('stickyNote');

      el.classList.toggle('is-card', note.variant === 'card');
      el.style.opacity = String(note.opacity);
      el.style.background = theme.background;
      el.style.border = showBorder ? '1.5px solid ' + theme.border : '1.5px solid transparent';

      const header = $('stickyHeader');
      header.style.background = theme.header;
      header.style.borderBottom = (!note.isCollapsed && theme.header !== theme.background)
        ? '1px solid ' + (showBorder ? blend(theme.header, theme.border, 0.22) : blend(theme.header, headerFg, 0.14))
        : 'none';

      const titleWrap = header.querySelector('.sticky-title-wrap');
      if (editingTitle && !note.isLocked) {
        titleWrap.innerHTML = '';
        const inp = document.createElement('input');
        inp.className = 'sticky-title-input';
        inp.value = note.title;
        inp.style.color = headerFg;
        const commit = () => {
          note.title = inp.value.trim() || '便签';
          editingTitle = false;
          render();
        };
        inp.addEventListener('blur', commit);
        inp.addEventListener('keydown', e => {
          if (e.key === 'Enter') commit();
          if (e.key === 'Escape') { editingTitle = false; render(); }
        });
        titleWrap.appendChild(inp);
        inp.focus();
        inp.select();
      } else {
        titleWrap.innerHTML = '';
        const span = document.createElement('span');
        span.id = 'stickyTitle';
        span.className = 'sticky-title';
        span.textContent = note.title;
        span.style.color = headerFg;
        span.title = note.isLocked ? '已锁定' : '双击修改标题';
        span.addEventListener('dblclick', () => {
          if (!note.isLocked) { editingTitle = true; render(); }
        });
        titleWrap.appendChild(span);
      }

      const doneCount = note.todos.filter(t => t.completed).length;
      const totalCount = note.todos.length;
      const stats = $('stickyStats');
      if (note.type === 'todo' && totalCount > 0) {
        const pct = Math.round((doneCount / totalCount) * 100);
        stats.textContent = doneCount + '/' + totalCount + ' (' + pct + '%)';
        stats.style.color = contrastingText(theme.header, theme.subText);
      } else if (note.type === 'table' && note.table) {
        stats.textContent = note.table.rows.length + '×' + (note.table.rows[0] ? note.table.rows[0].length : 0);
        stats.style.color = contrastingText(theme.header, theme.subText);
      } else {
        stats.textContent = '';
      }

      const btnAdd = $('btnAddTodo');
      btnAdd.style.display = ((note.type === 'todo' || note.type === 'table') && !note.isLocked && !note.isCollapsed) ? 'inline-flex' : 'none';
      btnAdd.title = note.type === 'table' ? '新增一行表格' : '添加新待办事项';
      btnAdd.style.color = headerFg;

      const btnCollapse = $('btnCollapse');
      btnCollapse.textContent = note.isCollapsed ? '▸' : '▾';
      btnCollapse.disabled = note.isLocked;
      btnCollapse.style.color = note.isCollapsed ? theme.accent : headerFg;

      const btnVariant = $('btnVariant');
      btnVariant.textContent = note.variant === 'strip' ? '长条' : '卡片';
      btnVariant.disabled = note.isLocked || note.isCollapsed;
      btnVariant.style.color = headerFg;

      const btnLock = $('btnLock');
      btnLock.textContent = note.isLocked ? '锁' : '开';
      btnLock.style.color = note.isLocked ? theme.accent : headerFg;

      const btnPin = $('btnPin');
      btnPin.textContent = note.isPinned ? '顶' : '浮';
      btnPin.style.color = note.isPinned ? theme.accent : headerFg;

      const body = $('stickyBody');
      body.style.display = note.isCollapsed ? 'none' : 'block';
      body.innerHTML = '';

      if (!note.isCollapsed) {
        if (note.type === 'todo') {
          const ul = document.createElement('ul');
          ul.className = 'todo-list';

          note.todos.forEach(item => {
            const li = document.createElement('li');
            li.className = 'todo-row';

            const cb = document.createElement('button');
            cb.type = 'button';
            cb.className = 'todo-check';
            cb.disabled = note.isLocked;
            cb.setAttribute('aria-label', item.completed ? '标记未完成' : '标记已完成');
            cb.style.borderColor = item.completed ? theme.accent : theme.subText;
            cb.style.background = item.completed ? theme.accent : 'transparent';
            cb.style.color = isLight(theme.accent) ? '#111111' : '#FFFFFF';
            cb.textContent = item.completed ? '✓' : '';
            cb.addEventListener('click', () => {
              if (note.isLocked) return;
              item.completed = !item.completed;
              render();
            });
            li.appendChild(cb);

            const wrap = document.createElement('div');
            wrap.className = 'todo-text-wrap';

            if (editingTodoId === item.id && !note.isLocked) {
              const inp = document.createElement('input');
              inp.className = 'todo-edit-input';
              inp.value = item.text;
              inp.style.color = theme.text;
              const commit = () => {
                const v = inp.value.trim();
                if (v) item.text = v;
                editingTodoId = null;
                render();
              };
              inp.addEventListener('blur', commit);
              inp.addEventListener('keydown', e => {
                if (e.key === 'Enter') commit();
                if (e.key === 'Escape') { editingTodoId = null; render(); }
              });
              wrap.appendChild(inp);
              queueMicrotask(() => { inp.focus(); inp.select(); });
            } else {
              const span = document.createElement('span');
              span.className = 'todo-text' + (item.completed ? ' is-done' : '');
              span.textContent = item.text;
              let fg = item.completed ? theme.subText : (item.color || theme.text);
              if (item.highlight) {
                span.style.background = item.highlight;
                if (isLight(item.highlight) && isLight(fg)) fg = '#111111';
              }
              span.style.color = fg;
              span.title = note.isLocked ? '' : '双击编辑文字';
              span.addEventListener('dblclick', () => {
                if (!note.isLocked) { editingTodoId = item.id; render(); }
              });
              wrap.appendChild(span);
            }
            li.appendChild(wrap);

            if (!note.isLocked) {
              const del = document.createElement('button');
              del.type = 'button';
              del.className = 'todo-del';
              del.textContent = '×';
              del.title = '删除此待办';
              del.addEventListener('click', () => {
                note.todos = note.todos.filter(t => t.id !== item.id);
                render();
              });
              li.appendChild(del);
            }

            ul.appendChild(li);
          });

          body.appendChild(ul);

          if (!note.isLocked) {
            const addRow = document.createElement('div');
            addRow.className = 'todo-add-row';
            const inp = document.createElement('input');
            inp.id = 'newTodoInput';
            inp.className = 'todo-add-input';
            inp.placeholder = '+  添加新待办事项（回车录入）...';
            inp.style.color = theme.text;
            inp.addEventListener('keydown', e => {
              if (e.key === 'Enter' && inp.value.trim()) {
                note.todos.push({
                  id: 't_' + Date.now(),
                  text: inp.value.trim(),
                  completed: false,
                  color: null,
                  highlight: null
                });
                render();
                queueMicrotask(() => { const el2 = $('newTodoInput'); if (el2) el2.focus(); });
              }
            });
            addRow.appendChild(inp);
            body.appendChild(addRow);
          }
        } else if (note.type === 'table') {
          const t = note.table;
          const cols = t.rows[0] ? t.rows[0].length : 0;
          const totalW = t.colWeights.reduce((a, b) => a + b, 0) || 1;
          const gridCol = blend(theme.background, theme.text, 0.16);
          const headerBg = blend(theme.header, theme.background, 0.32);
          const headerBottom = blend(gridCol, theme.accent, 0.35);
          const zebraBg = blend(theme.background, theme.text, 0.035);

          const wrap = document.createElement('div');
          wrap.className = 'table-wrap';

          const scroll = document.createElement('div');
          scroll.className = 'table-scroll';
          scroll.style.border = '1px solid ' + gridCol;

          const tableEl = document.createElement('table');
          tableEl.className = 'sticky-table';

          const colgroup = document.createElement('colgroup');
          for (let c = 0; c < cols; c++) {
            const colEl = document.createElement('col');
            colEl.style.width = ((t.colWeights[c] / totalW) * 100).toFixed(2) + '%';
            colgroup.appendChild(colEl);
          }
          tableEl.appendChild(colgroup);

          const buildRow = (rIdx, isHeaderRow) => {
            const tr = document.createElement('tr');
            const rowBase = isHeaderRow
              ? headerBg
              : ((rIdx - (t.hasHeader ? 1 : 0)) % 2 === 1 ? zebraBg : theme.background);

            t.rows[rIdx].forEach((cell, cIdx) => {
              const td = document.createElement(isHeaderRow ? 'th' : 'td');
              const isEditing = !note.isLocked && editingCell && editingCell.r === rIdx && editingCell.c === cIdx;
              const cellBg = cell.highlight || rowBase;
              td.style.background = cellBg;
              td.style.borderBottom = '1px solid ' + (isHeaderRow ? headerBottom : gridCol);
              if (cIdx + 1 < cols) td.style.borderRight = '1px solid ' + gridCol;
              if (isEditing) td.style.boxShadow = 'inset 0 0 0 1.5px ' + theme.accent;

              const fg = cell.color || contrastingText(cellBg, theme.text);
              td.style.color = fg;

              if (isEditing) {
                const inp = document.createElement('input');
                inp.className = 'table-cell-input';
                inp.value = cell.text;
                inp.style.color = contrastingText(cellBg, fg);
                inp.setAttribute('aria-label', '编辑第 ' + (rIdx + 1) + ' 行第 ' + (cIdx + 1) + ' 列');
                let settled = false;
                const commit = (nextNav) => {
                  if (settled) return;
                  settled = true;
                  cell.text = inp.value.trim();
                  if (nextNav === 'down') {
                    if (rIdx + 1 < t.rows.length) {
                      editingCell = { r: rIdx + 1, c: cIdx };
                    } else if (t.rows.length < 50) {
                      t.rows.push(Array.from({ length: cols }, () => ({ text: '', color: null, highlight: null })));
                      editingCell = { r: t.rows.length - 1, c: cIdx };
                    } else {
                      editingCell = null;
                    }
                  } else if (nextNav === 'next') {
                    if (cIdx + 1 < cols) {
                      editingCell = { r: rIdx, c: cIdx + 1 };
                    } else if (rIdx + 1 < t.rows.length) {
                      editingCell = { r: rIdx + 1, c: 0 };
                    } else if (t.rows.length < 50) {
                      t.rows.push(Array.from({ length: cols }, () => ({ text: '', color: null, highlight: null })));
                      editingCell = { r: t.rows.length - 1, c: 0 };
                    } else {
                      editingCell = null;
                    }
                  } else if (nextNav === 'prev') {
                    if (cIdx > 0) editingCell = { r: rIdx, c: cIdx - 1 };
                    else if (rIdx > 0) editingCell = { r: rIdx - 1, c: cols - 1 };
                    else editingCell = null;
                  } else {
                    editingCell = null;
                  }
                  render();
                };
                inp.addEventListener('blur', () => commit(null));
                inp.addEventListener('keydown', e => {
                  if (e.key === 'Enter') { e.preventDefault(); commit('down'); }
                  else if (e.key === 'Tab') { e.preventDefault(); commit(e.shiftKey ? 'prev' : 'next'); }
                  else if (e.key === 'Escape') { settled = true; editingCell = null; render(); }
                });
                inp.addEventListener('paste', e => {
                  const text = e.clipboardData ? e.clipboardData.getData('text/plain') : '';
                  if (text && (text.includes('\\t') || text.includes('\\n'))) {
                    e.preventDefault();
                    settled = true;
                    editingCell = null;
                    pasteTsvIntoTable(rIdx, cIdx, text);
                    render();
                  }
                });
                td.appendChild(inp);
                queueMicrotask(() => { inp.focus(); inp.select(); });
              } else {
                td.textContent = cell.text;
                td.title = note.isLocked ? cell.text : '点击编辑 · Tab/Enter 跳格';
                td.addEventListener('click', () => {
                  if (!note.isLocked) {
                    editingCell = { r: rIdx, c: cIdx };
                    render();
                  }
                });
              }

              if (!note.isLocked && cIdx + 1 < cols) {
                const resizer = document.createElement('span');
                resizer.className = 'col-resizer';
                resizer.title = '拖拽调整列宽 · 双击重置等宽';
                resizer.addEventListener('click', e => e.stopPropagation());
                resizer.addEventListener('dblclick', e => {
                  e.stopPropagation();
                  t.colWeights = Array.from({ length: cols }, () => 1.0);
                  render();
                });
                resizer.addEventListener('mousedown', e => {
                  e.preventDefault();
                  e.stopPropagation();
                  const startX = e.clientX;
                  const startL = t.colWeights[cIdx];
                  const startR = t.colWeights[cIdx + 1];
                  const pairSum = startL + startR;
                  const tablePx = tableEl.getBoundingClientRect().width || 400;
                  const totalWeight = t.colWeights.reduce((a, b) => a + b, 0) || 1;
                  const onMove = ev => {
                    const dw = ((ev.clientX - startX) / tablePx) * totalWeight;
                    const minW = Math.min(0.25, pairSum * 0.4);
                    const nextL = Math.max(minW, Math.min(pairSum - minW, startL + dw));
                    t.colWeights[cIdx] = Number(nextL.toFixed(3));
                    t.colWeights[cIdx + 1] = Number((pairSum - nextL).toFixed(3));
                    render();
                  };
                  const onUp = () => {
                    window.removeEventListener('mousemove', onMove);
                    window.removeEventListener('mouseup', onUp);
                  };
                  window.addEventListener('mousemove', onMove);
                  window.addEventListener('mouseup', onUp);
                });
                td.appendChild(resizer);
              }

              tr.appendChild(td);
            });
            return tr;
          };

          if (t.hasHeader && t.rows.length > 0) {
            const thead = document.createElement('thead');
            thead.appendChild(buildRow(0, true));
            tableEl.appendChild(thead);
          }

          const tbody = document.createElement('tbody');
          const startRow = t.hasHeader ? 1 : 0;
          for (let r = startRow; r < t.rows.length; r++) {
            tbody.appendChild(buildRow(r, false));
          }
          tableEl.appendChild(tbody);
          scroll.appendChild(tableEl);
          wrap.appendChild(scroll);

          if (!note.isLocked) {
            const footer = document.createElement('div');
            footer.className = 'table-footer';

            const left = document.createElement('div');
            left.className = 'table-footer-left';

            const addRowBtn = document.createElement('button');
            addRowBtn.type = 'button';
            addRowBtn.className = 'table-action-btn';
            addRowBtn.textContent = '+ 新增行';
            addRowBtn.disabled = t.rows.length >= 50;
            addRowBtn.style.color = theme.subText;
            addRowBtn.addEventListener('click', () => {
              if (t.rows.length >= 50) return;
              t.rows.push(Array.from({ length: cols }, () => ({ text: '', color: null, highlight: null })));
              editingCell = { r: t.rows.length - 1, c: 0 };
              render();
            });

            const addColBtn = document.createElement('button');
            addColBtn.type = 'button';
            addColBtn.className = 'table-action-btn';
            addColBtn.textContent = '+ 新增列';
            addColBtn.disabled = cols >= 12;
            addColBtn.style.color = theme.subText;
            addColBtn.addEventListener('click', () => {
              if (cols >= 12) return;
              t.rows.forEach((row, idx) => {
                row.push({ text: idx === 0 && t.hasHeader ? '列' + (cols + 1) : '', color: null, highlight: null });
              });
              t.colWeights.push(1.0);
              editingCell = { r: 0, c: cols };
              render();
            });

            left.appendChild(addRowBtn);
            left.appendChild(addColBtn);

            const copyTsvBtn = document.createElement('button');
            copyTsvBtn.type = 'button';
            copyTsvBtn.className = 'table-action-btn';
            copyTsvBtn.textContent = '复制 TSV';
            copyTsvBtn.style.color = theme.subText;
            copyTsvBtn.addEventListener('click', async () => {
              try {
                await navigator.clipboard.writeText(tableToTsv(t));
                copyTsvBtn.textContent = '已复制';
                setTimeout(() => { copyTsvBtn.textContent = '复制 TSV'; }, 1200);
              } catch {}
            });

            footer.appendChild(left);
            footer.appendChild(copyTsvBtn);
            wrap.appendChild(footer);
          }

          body.appendChild(wrap);
        } else {
          const ta = document.createElement('textarea');
          ta.className = 'note-textarea';
          ta.value = note.content;
          ta.readOnly = note.isLocked;
          ta.style.color = theme.text;
          ta.style.fontSize = (note.fontSize * 1.333).toFixed(1) + 'px';
          ta.addEventListener('input', () => { note.content = ta.value; renderMetaAndJson(); });
          ta.addEventListener('wheel', e => {
            if (!e.ctrlKey || note.isLocked) return;
            e.preventDefault();
            const step = e.deltaY < 0 ? 0.5 : -0.5;
            note.fontSize = Math.max(7.5, Math.min(20.0, Math.round((note.fontSize + step) * 2) / 2));
            render();
          }, { passive: false });
          ta.addEventListener('keydown', e => {
            if (e.ctrlKey && e.key === '0' && !note.isLocked) {
              e.preventDefault();
              note.fontSize = 9.5;
              render();
            }
          });
          body.appendChild(ta);
        }
      }

      // Sync inspector controls
      $('modeTodoBtn').setAttribute('aria-pressed', String(note.type === 'todo'));
      $('modeTextBtn').setAttribute('aria-pressed', String(note.type === 'text'));
      $('modeTableBtn').setAttribute('aria-pressed', String(note.type === 'table'));

      const ctxBtn = $('clearDoneBtn');
      if (note.type === 'table') {
        ctxBtn.disabled = false;
        ctxBtn.textContent = note.table.hasHeader ? '表头：已固定' : '表头：已关闭';
        ctxBtn.setAttribute('aria-pressed', String(note.table.hasHeader));
      } else {
        ctxBtn.disabled = note.type !== 'todo' || doneCount === 0;
        ctxBtn.textContent = doneCount > 0 ? '清理已完成 (' + doneCount + ')' : '清理已完成';
        ctxBtn.removeAttribute('aria-pressed');
      }

      const hasCustom = Boolean(note.backgroundColor || note.headerColor || note.borderColor || note.textColor || note.accentColor);
      $('resetColorsBtn').disabled = !hasCustom;

      $('borderColorPicker').value = theme.border;
      $('borderNoneBtn').setAttribute('aria-pressed', String(note.borderColor === 'none'));
      $('bgColorPicker').value = theme.background;
      $('headerColorPicker').value = theme.header;
      $('headerMatchBgBtn').setAttribute('aria-pressed', String(note.headerColor === theme.background));
      $('textColorPicker').value = theme.text;
      $('accentColorPicker').value = theme.accent;

      document.querySelectorAll('#themeGrid button').forEach(btn => {
        btn.setAttribute('aria-pressed', String(btn.dataset.key === note.color && !hasCustom));
      });
      document.querySelectorAll('#opacityGroup button').forEach(btn => {
        btn.setAttribute('aria-pressed', String(Math.abs(Number(btn.dataset.op) - note.opacity) < 0.02));
      });

      renderMetaAndJson();
    }

    function renderMetaAndJson() {
      $('stageMeta').textContent = 'Schema v2 · ' + note.fontSize.toFixed(1) + 'pt · ' + Math.round(note.opacity * 100) + '% 不透明度';
      const exported = {
        id: note.id,
        title: note.title,
        type: note.type,
        variant: note.variant,
        color: note.color,
        opacity: note.opacity,
        isLocked: note.isLocked,
        isPinned: note.isPinned,
        isCollapsed: note.isCollapsed
      };
      if (Math.abs(note.fontSize - 9.5) > 0.01) exported.fontSize = note.fontSize;
      if (note.backgroundColor) exported.backgroundColor = note.backgroundColor;
      if (note.headerColor) exported.headerColor = note.headerColor;
      if (note.borderColor) exported.borderColor = note.borderColor;
      if (note.textColor) exported.textColor = note.textColor;
      if (note.accentColor) exported.accentColor = note.accentColor;
      if (note.type === 'todo') exported.todos = note.todos;
      else if (note.type === 'table') exported.table = note.table;
      else exported.content = note.content;

      $('jsonPreview').textContent = JSON.stringify({ version: 2, notes: [exported] }, null, 2);
    }

    // Build theme buttons
    THEMES.forEach(t => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'theme-btn';
      btn.dataset.key = t.key;
      btn.innerHTML = '<span class="swatch" style="background:' + t.background + ';border-color:' + t.border + '"></span><span>' + t.name + '</span>';
      btn.addEventListener('click', () => {
        note.color = t.key;
        note.backgroundColor = null;
        note.headerColor = null;
        note.borderColor = null;
        note.textColor = null;
        note.accentColor = null;
        render();
      });
      $('themeGrid').appendChild(btn);
    });

    // Build opacity buttons
    OPACITIES.forEach(op => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.dataset.op = String(op);
      btn.textContent = Math.round(op * 100) + '%';
      btn.addEventListener('click', () => { note.opacity = op; render(); });
      $('opacityGroup').appendChild(btn);
    });

    // Wire events
    $('btnAddTodo').addEventListener('click', () => {
      if (note.type === 'table' && !note.isLocked) {
        const cols = note.table.rows[0] ? note.table.rows[0].length : 3;
        if (note.table.rows.length < 50) {
          note.table.rows.push(Array.from({ length: cols }, () => ({ text: '', color: null, highlight: null })));
          editingCell = { r: note.table.rows.length - 1, c: 0 };
          render();
        }
        return;
      }
      const inp = $('newTodoInput');
      if (inp) inp.focus();
    });
    $('btnCollapse').addEventListener('click', () => { if (!note.isLocked) { note.isCollapsed = !note.isCollapsed; render(); } });
    $('btnVariant').addEventListener('click', () => { if (!note.isLocked && !note.isCollapsed) { note.variant = note.variant === 'strip' ? 'card' : 'strip'; render(); } });
    $('btnLock').addEventListener('click', () => { note.isLocked = !note.isLocked; editingTitle = false; editingTodoId = null; editingCell = null; render(); });
    $('btnPin').addEventListener('click', () => { note.isPinned = !note.isPinned; render(); });

    $('modeTodoBtn').addEventListener('click', () => { note.type = 'todo'; editingCell = null; render(); });
    $('modeTextBtn').addEventListener('click', () => { note.type = 'text'; editingCell = null; render(); });
    $('modeTableBtn').addEventListener('click', () => { note.type = 'table'; editingTodoId = null; render(); });
    $('clearDoneBtn').addEventListener('click', () => {
      if (note.type === 'table') {
        note.table.hasHeader = !note.table.hasHeader;
      } else {
        note.todos = note.todos.filter(t => !t.completed);
      }
      render();
    });
    $('resetDemoBtn').addEventListener('click', () => { note = createInitialNote(); editingTitle = false; editingTodoId = null; editingCell = null; render(); });

    $('borderColorPicker').addEventListener('input', e => { note.borderColor = e.target.value.toUpperCase(); render(); });
    $('borderNoneBtn').addEventListener('click', () => { note.borderColor = note.borderColor === 'none' ? null : 'none'; render(); });
    $('borderDefaultBtn').addEventListener('click', () => { note.borderColor = null; render(); });

    $('bgColorPicker').addEventListener('input', e => { note.backgroundColor = e.target.value.toUpperCase(); render(); });
    $('bgDefaultBtn').addEventListener('click', () => { note.backgroundColor = null; render(); });

    $('headerColorPicker').addEventListener('input', e => { note.headerColor = e.target.value.toUpperCase(); render(); });
    $('headerMatchBgBtn').addEventListener('click', () => {
      const { theme } = resolveTheme(note);
      note.headerColor = note.headerColor === theme.background ? null : theme.background;
      render();
    });
    $('headerDefaultBtn').addEventListener('click', () => { note.headerColor = null; render(); });

    $('textColorPicker').addEventListener('input', e => { note.textColor = e.target.value.toUpperCase(); render(); });
    $('textDefaultBtn').addEventListener('click', () => { note.textColor = null; render(); });

    $('accentColorPicker').addEventListener('input', e => { note.accentColor = e.target.value.toUpperCase(); render(); });
    $('accentDefaultBtn').addEventListener('click', () => { note.accentColor = null; render(); });

    $('resetColorsBtn').addEventListener('click', () => {
      note.backgroundColor = null;
      note.headerColor = null;
      note.borderColor = null;
      note.textColor = null;
      note.accentColor = null;
      render();
    });

    $('copyJsonBtn').addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText($('jsonPreview').textContent);
        const btn = $('copyJsonBtn');
        btn.textContent = '已复制';
        setTimeout(() => { btn.textContent = '复制 JSON'; }, 1200);
      } catch {
        $('copyJsonBtn').textContent = '请手动复制';
      }
    });

    render();
  </script>
</body>
</html>
`;

const server = http.createServer((req, res) => {
  const url = new URL(req.url || '/', `http://${req.headers.host || 'localhost'}`);

  if (url.pathname === '/health') {
    res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
    res.end(JSON.stringify({ ok: true }));
    return;
  }

  res.writeHead(200, {
    'Content-Type': 'text/html; charset=utf-8',
    'Cache-Control': 'no-store',
  });
  res.end(HTML);
});

server.listen(PORT, HOST, () => {
  console.log(`ZenNotes preview server listening on http://${HOST}:${PORT}`);
});
