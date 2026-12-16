//! Embedded single-page shell for the live-preview server.
//!
//! The page is dependency-free (no CDN, no build step) and inlines its CSS and
//! JavaScript so the server ships as one static binary. Placeholders are
//! replaced in `server::app_shell`.
//!
//! The shell serves every diagram type: a tab bar selects the type, and each
//! tab has its own file tree, syntax highlighting, starter template and
//! export formats.

use crate::plugin::TypeInfo;

/// HTML/CSS/JS for the editor. Placeholders: `__ROOT__` (escaped directory),
/// `__ROOT_JSON__` (JSON string), `__TABS__` (the type tabs), `__TYPES_JSON__`
/// (the type catalog), `__TREES__` (one tree panel per type) and
/// `__DEBOUNCE__` (milliseconds).
pub const SHELL: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>swimflow live preview</title>
<link rel="icon" href="/favicon.ico" sizes="any">
<style>
:root {
  color-scheme: light;
  --font-ui: system-ui, -apple-system, 'Segoe UI', sans-serif;
  --ui: .875rem;
  --ui-small: .75rem;
  --bg: #f6f6f7;
  --surface: #ffffff;
  --surface-alt: #f4f4f5;
  --surface-sunken: #fbfbfb;
  --line: #e4e4e7;
  --line-strong: #d4d4d8;
  --text: #18181b;
  --muted: #52525b;
  --faint: #71717a;
  --ghost: #a1a1aa;
  --accent: #2563eb;
  --accent-strong: #1e3a8a;
  --accent-soft: #dbeafe;
  --selection: #bfdbfe;
  --danger: #b91c1c;
  --radius: 8px;
  --shadow: 0 1px 2px rgba(0, 0, 0, .05), 0 10px 30px rgba(0, 0, 0, .06);
}
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; }
body { font-family: var(--font-ui); font-size: var(--ui); color: var(--text); background: var(--bg); display: flex; flex-direction: column; height: 100vh; height: 100dvh; }
.bar { display: flex; flex-wrap: nowrap; gap: .5rem; align-items: center; min-height: 48px; padding: .4rem .75rem; background: var(--surface); border-bottom: 1px solid var(--line); }
.brand { font-weight: 700; letter-spacing: -.01em; }
.path { color: var(--faint); font-size: var(--ui); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 30ch; min-width: 0; flex: 0 1 auto; }
.status { margin-left: auto; display: inline-flex; align-items: center; justify-content: flex-end; gap: .35rem; min-width: 10ch; font-size: var(--ui); color: var(--faint); white-space: nowrap; }
.status:not(:empty)::before { content: ""; width: .4rem; height: .4rem; flex: none; border-radius: 50%; background: currentColor; opacity: .7; }
.status.bad { color: var(--danger); }
button, .button { appearance: none; display: inline-flex; align-items: center; justify-content: center; font: inherit; font-size: var(--ui); line-height: 1.2; height: 2rem; padding: 0 .7rem; border: 1px solid var(--line-strong); border-radius: var(--radius); background: var(--surface); color: inherit; cursor: pointer; text-decoration: none; white-space: nowrap; transition: background-color .12s, border-color .12s, color .12s; }
button:disabled { opacity: .45; cursor: default; }
button:hover:not(:disabled), .button:hover { background: var(--surface-alt); }
:where(button, .button, select, input):focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.layout { flex: 1; display: grid; grid-template-columns: 260px 1fr; min-height: 0; }
.sidebar { border-right: 1px solid var(--line); background: var(--surface); overflow: auto; padding: .625rem; min-height: 0; }
.type-picker { position: relative; margin-left: .25rem; padding-left: .5rem; border-left: 1px solid var(--line); }
.type-button { gap: .4rem; border-color: transparent; background: var(--accent-soft); color: var(--accent-strong); font-weight: 600; }
.type-button:hover:not(:disabled) { background: var(--selection); }
.type-button::after { content: ""; width: .4rem; height: .4rem; margin-top: -.2rem; border: solid currentColor; border-width: 0 1.5px 1.5px 0; transform: rotate(45deg); }
.type-button[aria-expanded="true"]::after { margin-top: .2rem; transform: rotate(225deg); }
.type-tabs { position: absolute; z-index: 20; top: calc(100% + .25rem); left: .5rem; display: flex; flex-direction: column; gap: 1px; min-width: 11rem; max-height: calc(100vh - 4rem); padding: .25rem; overflow-y: auto; border: 1px solid var(--line-strong); border-radius: var(--radius); background: var(--surface); box-shadow: var(--shadow); }
.type-tabs[hidden] { display: none; }
.type-tab { display: flex; align-items: center; justify-content: flex-start; height: 2rem; padding: 0 .7rem; border: 0; border-radius: calc(var(--radius) - 2px); background: transparent; font-size: var(--ui); font-weight: 500; line-height: 1; color: var(--text); text-align: left; white-space: nowrap; }
.type-tab:hover:not(:disabled) { background: var(--surface-alt); }
.type-tab[aria-selected="true"] { background: var(--accent-soft); color: var(--accent-strong); font-weight: 600; box-shadow: none; }
.type-tab:focus-visible { outline-offset: -2px; }
.sidebar-toggle { display: inline-flex; align-items: center; justify-content: center; width: 2rem; height: 2rem; padding: 0; border-color: transparent; background: transparent; color: var(--muted); font-size: 1rem; }
.sidebar-toggle:hover:not(:disabled) { background: var(--surface-alt); color: var(--text); }
/* The pane toolbars: one quiet strip per pane, with the controls that act
   on that pane. Buttons are borderless until hovered; groups are split by
   thin separators. */
.toolbar { display: flex; align-items: center; gap: .25rem; flex: none; min-height: 2.5rem; padding: .25rem .5rem; }
/* The toolbars must not clip (no overflow) so the format menu can hang
   below them, above the preview iframe. */
.preview-pane > .toolbar { position: relative; z-index: 30; }
.editor-pane > .toolbar { background: var(--surface); border-bottom: 1px solid var(--line); }
.preview-pane > .toolbar { padding: 0 0 .5rem; }
.toolbar-title { font-size: var(--ui-small); font-weight: 600; text-transform: uppercase; letter-spacing: .05em; color: var(--faint); padding-left: .25rem; }
.toolbar .spacer { flex: 1; }
.toolbar .sep { width: 1px; align-self: stretch; margin: .35rem .25rem; background: var(--line); }
.toolbar .group { display: inline-flex; }
.tool { gap: .35rem; height: 1.85rem; padding: 0 .55rem; border-color: transparent; background: transparent; color: var(--muted); }
.tool:hover:not(:disabled) { background: var(--surface-alt); color: var(--text); }
.tool .icon { font-size: 1.05em; line-height: 1; }
.preview-toggle::before { content: "\2922"; font-size: 1.05em; line-height: 1; }
.preview-toggle[aria-pressed="true"] { background: var(--accent-soft); color: var(--accent-strong); }
.preview-toggle[aria-pressed="true"]::before { content: "\2921"; }
.export { position: relative; display: inline-flex; }
.export-main, .export-more { height: 1.85rem; border-color: var(--accent); background: var(--accent); color: #fff; }
.export-main { gap: .3rem; border-top-right-radius: 0; border-bottom-right-radius: 0; }
.export-more { width: 1.85rem; padding: 0; border-left-color: rgba(255, 255, 255, .35); border-top-left-radius: 0; border-bottom-left-radius: 0; }
.export-more::after { content: ""; width: .35rem; height: .35rem; margin-top: -.2rem; border: solid currentColor; border-width: 0 1.5px 1.5px 0; transform: rotate(45deg); }
.export-main:hover:not(:disabled), .export-more:hover:not(:disabled) { background: #1d4ed8; border-color: #1d4ed8; border-left-color: rgba(255, 255, 255, .35); }
.export-main:disabled { background: var(--surface); border-color: var(--line-strong); color: inherit; }
.export-main:disabled + .export-more { background: var(--surface); border-color: var(--line-strong); color: var(--muted); }
.format-menu { position: absolute; z-index: 1000; top: calc(100% + .25rem); right: 0; display: flex; flex-direction: column; gap: 1px; min-width: 10rem; padding: .25rem; border: 1px solid var(--line-strong); border-radius: var(--radius); background: var(--surface); box-shadow: var(--shadow); }
.format-menu[hidden] { display: none; }
.format-menu button { justify-content: flex-start; gap: .5rem; height: 2rem; border: 0; border-radius: calc(var(--radius) - 2px); background: transparent; }
.format-menu button::before { content: ""; width: .9rem; text-align: center; }
.format-menu button[aria-checked="true"] { color: var(--accent-strong); font-weight: 600; }
.format-menu button[aria-checked="true"]::before { content: "\2713"; }
body.no-sidebar .layout { grid-template-columns: 1fr; }
body.no-sidebar .sidebar { display: none; }
body.preview-expanded .layout { grid-template-columns: 1fr; grid-template-rows: 1fr; }
body.preview-expanded .sidebar { display: none; }
body.preview-expanded .panes { grid-template-columns: 1fr; grid-template-rows: 1fr; }
body.preview-expanded .editor-pane,
body.preview-expanded .divider { display: none; }
body.preview-expanded .preview-pane { padding: 0; }
body.preview-expanded .preview-pane > .toolbar { padding: .25rem .5rem; background: var(--surface); border-bottom: 1px solid var(--line); }
body.preview-expanded #preview { border: 0; border-radius: 0; box-shadow: none; }
.sidebar input[type="search"] { width: 100%; padding: .35rem .5rem; border: 1px solid var(--line-strong); border-radius: var(--radius); font: inherit; background: var(--surface); margin-bottom: .5rem; }
.sidebar input[type="search"]:focus { border-color: var(--accent); outline: 2px solid var(--accent-soft); outline-offset: 0; }
.sidebar-actions { display: flex; flex-wrap: wrap; gap: .35rem; margin-bottom: .5rem; }
.sidebar-actions .button { padding: 0 .55rem; }
ul.tree { list-style: none; margin: 0; padding-left: .75rem; }
ul.tree ul.tree { border-left: 1px solid var(--line); }
li.file > a { display: block; padding: .2rem .4rem .2rem .5rem; border-left: 2px solid transparent; border-radius: 6px; color: var(--accent); text-decoration: none; font-size: var(--ui); }
li.file > a:hover { background: var(--surface-alt); }
li.file > a.active { background: var(--accent-soft); border-left-color: var(--accent); color: var(--accent-strong); font-weight: 600; }
li.file > a:focus-visible, summary:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
summary { cursor: pointer; font-size: var(--ui); font-weight: 600; color: var(--muted); padding: .15rem 0; }
summary:hover { color: var(--text); }
.tree-empty { color: var(--faint); font-size: var(--ui); }
.session { margin-bottom: .5rem; padding-bottom: .5rem; border-bottom: 1px solid var(--line); }
.session-title { display: flex; align-items: baseline; gap: .4rem; margin: 0 0 .25rem; font-size: var(--ui-small); text-transform: uppercase; letter-spacing: .05em; color: var(--faint); }
.session-hint { text-transform: none; letter-spacing: 0; color: var(--ghost); }
li.file.session-file { display: flex; align-items: center; gap: .25rem; }
li.file.session-file > a { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
li.file.session-file > .remove { padding: 0 .3rem; font-size: var(--ui); line-height: 1.3; color: var(--ghost); border-color: transparent; background: transparent; }
li.file.session-file > .remove:hover { color: var(--danger); background: #fef2f2; }
.panes { display: grid; grid-template-columns: var(--split, 45%) 9px 1fr; min-height: 0; }
.editor-pane, .preview-pane { min-width: 0; min-height: 0; display: flex; flex-direction: column; }
.preview-pane { padding: .75rem; background: var(--bg); }
.divider { position: relative; touch-action: none; cursor: col-resize; background: transparent; border: 0; padding: 0; }
.divider::before { content: ""; position: absolute; top: 0; bottom: 0; left: 50%; width: 1px; transform: translateX(-50%); background: var(--line); }
.divider:hover::before, .divider:focus-visible::before, body.splitting .divider::before { width: 2px; background: var(--accent); }
.divider:focus-visible { outline: none; }
body.splitting { cursor: col-resize; user-select: none; }
body.splitting iframe { pointer-events: none; }
.editor { position: relative; flex: 1; min-width: 0; min-height: 0; background: var(--surface-sunken); }
#source, #highlight { position: absolute; inset: 0; margin: 0; border: 0; padding: 1rem; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: var(--editor-font, var(--ui)); line-height: 1.55; tab-size: 2; font-variant-ligatures: none; white-space: pre-wrap; overflow-wrap: break-word; word-break: normal; }
#highlight { overflow: hidden; pointer-events: none; color: var(--text); }
#source { overflow: auto; resize: none; outline: none; background: transparent; color: transparent; caret-color: var(--accent); z-index: 1; }
#source::placeholder { color: var(--ghost); }
/* The textarea is stacked on the highlighted text: a translucent selection
   lets that text show through instead of hiding it. */
#source::selection { background: rgba(59, 130, 246, .28); color: transparent; }
#highlight .tok-comment { color: var(--faint); }
#highlight .tok-string { color: #0f766e; }
#highlight .tok-keyword { color: #7c3aed; font-weight: 600; }
#highlight .tok-attr { color: #b45309; }
#highlight .tok-edge { color: #dc2626; }
#highlight .tok-number { color: #2563eb; }
#highlight .tok-op { color: var(--muted); }
#preview { flex: 1; width: 100%; min-width: 0; min-height: 0; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); box-shadow: var(--shadow); }
@media (max-width: 900px) {
  .layout { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
  .sidebar { max-height: 200px; border-right: 0; border-bottom: 1px solid var(--line); }
  .panes { grid-template-columns: 1fr; grid-template-rows: 1fr 1fr; }
  .bar { flex-wrap: wrap; }
  .path { display: none; }
  .type-picker { margin-left: 0; padding-left: 0; border-left: 0; }
  .type-tabs { left: 0; }
  .divider { display: none; }
  .editor-pane { border-bottom: 1px solid var(--line); }
  .preview-pane { padding: .5rem; }
}
</style>
</head>
<body>
<header class="bar">
  <button type="button" class="sidebar-toggle" id="sidebar-toggle" aria-controls="sidebar" aria-expanded="true" aria-label="Show or hide the file list" title="Show or hide the file list (Ctrl+B)">&#9776;</button>
  <span class="brand">swimflow</span>
  <div class="type-picker">
    <button type="button" class="type-button" id="type-button" aria-haspopup="listbox" aria-expanded="false" aria-controls="type-tabs" aria-label="Diagram type" title="Diagram type"><span id="type-label"></span></button>
    <div class="type-tabs" id="type-tabs" role="listbox" aria-label="Diagram type" hidden>__TABS__</div>
  </div>
  <span class="path" id="path" title="Served directory">__ROOT__</span>
  <span class="status" id="status" aria-live="polite"></span>
</header>
<div class="layout">
  <aside class="sidebar" id="sidebar" aria-label="Diagram files">
    <div class="sidebar-actions">
      <button type="button" id="new" title="Create a new diagram in this browser session">New</button>
      <label class="button" for="import" title="Import diagram files from your computer into this browser session">Import</label>
      <input type="file" id="import" accept=".diag" multiple hidden>
      <label class="button" for="import-folder" title="Import a folder of diagram files into this browser session">Folder</label>
      <input type="file" id="import-folder" webkitdirectory directory multiple hidden>
    </div>
    <input type="search" id="filter" placeholder="Filter files&hellip;" autocomplete="off" aria-label="Filter files">
    <section id="session" class="session" hidden aria-label="Files in this browser session">
      <h2 class="session-title">In this session<span class="session-hint">never written to disk</span></h2>
      <ul class="tree" id="session-tree"></ul>
    </section>
    <div id="tree">__TREES__</div>
  </aside>
  <main class="panes">
    <section class="editor-pane" aria-label="Diagram source">
      <div class="toolbar" role="toolbar" aria-label="Editor">
        <span class="group" role="group" aria-label="Editor font size">
          <button type="button" class="tool" id="font-smaller" title="Smaller editor text (Ctrl+-)" aria-label="Smaller editor text">A&minus;</button>
          <button type="button" class="tool" id="font-larger" title="Larger editor text (Ctrl++, Ctrl+0 resets)" aria-label="Larger editor text">A+</button>
        </span>
        <span class="sep" aria-hidden="true"></span>
        <button type="button" class="tool" id="reindent" disabled title="Re-indent the whole source from its brackets"><span class="icon" aria-hidden="true">&#8677;</span>Re-indent</button>
      </div>
      <div class="editor">
        <pre id="highlight" aria-hidden="true"></pre>
        <textarea id="source" spellcheck="false" placeholder="Select a .diag file&hellip;" disabled aria-label="Diagram source"></textarea>
      </div>
    </section>
    <div class="divider" id="divider" role="separator" aria-orientation="vertical" aria-label="Resize editor and preview" title="Drag to resize (double-click to reset)" tabindex="0"></div>
    <section class="preview-pane" aria-label="Rendered diagram">
      <div class="toolbar" role="toolbar" aria-label="Preview">
        <span class="toolbar-title">Preview</span>
        <span class="spacer"></span>
        <button type="button" class="tool preview-toggle" id="preview-toggle" aria-controls="preview" aria-pressed="false" aria-label="Expand preview" title="Expand the rendered preview to the window">Expand</button>
        <span class="sep" aria-hidden="true"></span>
        <div class="export">
          <button type="button" class="export-main" id="download" disabled title="Export the current buffer (Ctrl+S exports the source)">Download <span id="format-label">SVG</span></button><button type="button" class="export-more" id="format-button" aria-haspopup="menu" aria-expanded="false" aria-controls="format-menu" aria-label="Choose the export format" title="Choose the export format"></button>
          <div class="format-menu" id="format-menu" role="menu" aria-label="Export format" hidden>
            <button type="button" role="menuitemradio" id="format-source" data-format="diag" aria-checked="false">.diag source</button>
            <button type="button" role="menuitemradio" data-format="svg" aria-checked="true">SVG</button>
            <button type="button" role="menuitemradio" data-format="png" aria-checked="false">PNG</button>
            <button type="button" role="menuitemradio" data-format="pdf" aria-checked="false">PDF</button>
            <button type="button" role="menuitemradio" data-format="html" aria-checked="false">HTML bundle</button>
          </div>
        </div>
      </div>
      <iframe id="preview" title="Rendered diagram preview"></iframe>
    </section>
  </main>
</div>
<script>
// Dependency-free syntax highlighter for the DSL. Deliberately approximate:
// it is a highlighter, not a parser, and must never throw on partial input.
// The grammar depends on the diagram type, so the editor can highlight an
// activity, a sequence, a tree, a treemap, a venn, an euler, a sankey, a
// sunburst, a pie, a manifest, a gantt, a timing or a state machine diagram alike. Exposed on `window` so the Node regression harness can
// exercise it without a DOM.
// See `tests/highlight_runtime.js`.
(function (global) {
  'use strict';
  var GRAMMARS = {
    activity: {
      keywords: {
        diagram: true, actdiag: true, lane: true, class: true, plugin: true,
        legend: true, entry: true, numbered: true, orientation: true
      },
      relations: ['<->', '-->', '->', '<-', '--', '=>']
    },
    sequence: {
      keywords: {
        sequence: true, participant: true, as: true, note: true, over: true,
        loop: true, opt: true, par: true, alt: true, else: true, and: true,
        critical: true, break: true, end: true
      },
      relations: ['->>', '-->', '->', '--']
    },
    tree: {
      keywords: { tree: true, root: true, orientation: true },
      relations: ['->']
    },
    bst: {
      keywords: { bst: true, root: true, orientation: true },
      relations: ['->']
    },
    treemap: {
      keywords: { treemap: true, root: true, class: true },
      relations: []
    },
    venn: {
      keywords: { venn: true, center: true, class: true },
      relations: []
    },
    euler: {
      keywords: { euler: true, class: true, overlap: true, overlaps: true, disjoint: true },
      relations: []
    },
    sankey: {
      keywords: { sankey: true, class: true },
      relations: ['->']
    },
    sunburst: {
      keywords: { sunburst: true, root: true, class: true },
      relations: []
    },
    pie: {
      keywords: { pie: true, root: true, class: true, legend: true },
      relations: []
    },
    manifest: {
      keywords: {
        manifest: true, group: true, column: true, row: true, rowgroup: true,
        remove: true, override: true, class: true
      },
      relations: []
    },
    gantt: {
      keywords: {
        gantt: true, lane: true, task: true, milestone: true, class: true, at: true,
        from: true, after: true, lag: true, for: true, to: true, until: true
      },
      relations: ['->']
    },
    timing: {
      keywords: {
        timing: true, clock: true, signal: true, marker: true, class: true,
        for: true, at: true, region: true, from: true, to: true
      },
      relations: []
    },
    state: {
      keywords: {
        state: true, start: true, class: true
      },
      relations: ['->']
    }
  };
  var NAME_START = /[A-Za-z_]/;
  var NAME_BODY = /[A-Za-z0-9_.\-]/;

  function escapeHtml(value) {
    return value.replace(/[&<>]/g, function (ch) {
      if (ch === '&') return '&amp;';
      if (ch === '<') return '&lt;';
      return '&gt;';
    });
  }

  function isDigit(ch) { return ch >= '0' && ch <= '9'; }

  function highlightSource(text, type) {
    var grammar = GRAMMARS[type] || GRAMMARS.activity;
    var KEYWORDS = grammar.keywords;
    var RELATIONS = grammar.relations;
    var out = '';
    var i = 0;
    var n = text.length;
    var inAttrs = false;
    while (i < n) {
      var c = text[i];
      var two = text.substr(i, 2);

      if (c === '#' || two === '//') {
        var lineEnd = text.indexOf('\n', i);
        if (lineEnd < 0) lineEnd = n;
        out += '<span class="tok-comment">' + escapeHtml(text.slice(i, lineEnd)) + '</span>';
        i = lineEnd;
        continue;
      }
      if (two === '/*') {
        var blockEnd = text.indexOf('*/', i + 2);
        blockEnd = blockEnd < 0 ? n : blockEnd + 2;
        out += '<span class="tok-comment">' + escapeHtml(text.slice(i, blockEnd)) + '</span>';
        i = blockEnd;
        continue;
      }
      if (c === '"' || c === "'") {
        var triple = text.substr(i, 3) === c + c + c;
        var delim = triple ? c + c + c : c;
        var j = i + delim.length;
        var closed = false;
        while (j < n) {
          if (text.substr(j, delim.length) === delim && text[j - 1] !== '\\') {
            j += delim.length;
            closed = true;
            break;
          }
          j++;
        }
        if (!closed) j = n;
        out += '<span class="tok-string">' + escapeHtml(text.slice(i, j)) + '</span>';
        i = j;
        continue;
      }

      var relation = null;
      for (var r = 0; r < RELATIONS.length; r++) {
        if (text.substr(i, RELATIONS[r].length) === RELATIONS[r]) { relation = RELATIONS[r]; break; }
      }
      if (relation) {
        out += '<span class="tok-edge">' + relation + '</span>';
        i += relation.length;
        continue;
      }
      if (isDigit(c) || (c === '.' && isDigit(text[i + 1])) || (c === '-' && isDigit(text[i + 1]))) {
        var numEnd = i + 1;
        while (numEnd < n && (isDigit(text[numEnd]) || text[numEnd] === '.')) numEnd++;
        out += '<span class="tok-number">' + escapeHtml(text.slice(i, numEnd)) + '</span>';
        i = numEnd;
        continue;
      }
      if (NAME_START.test(c)) {
        var nameEnd = i + 1;
        while (nameEnd < n && NAME_BODY.test(text[nameEnd])) nameEnd++;
        var name = text.slice(i, nameEnd);
        var look = nameEnd;
        while (look < n && (text[look] === ' ' || text[look] === '\t')) look++;
        var cls = 'tok-name';
        if (KEYWORDS[name]) cls = 'tok-keyword';
        else if (inAttrs && text[look] === '=') cls = 'tok-attr';
        out += '<span class="' + cls + '">' + escapeHtml(name) + '</span>';
        i = nameEnd;
        continue;
      }
      if (c === '[') inAttrs = true;
      if (c === ']') inAttrs = false;
      if ('[]{}();,=:%'.indexOf(c) >= 0) {
        out += '<span class="tok-op">' + escapeHtml(c) + '</span>';
        i++;
        continue;
      }
      out += escapeHtml(c);
      i++;
    }
    return out + '\n';
  }

  global.swimflowHighlight = highlightSource;
  global.swimflowGrammars = GRAMMARS;
})(window);
</script>
<script>
// Auto-indentation for the editor. Pure text in, text out: every function
// takes the source and the selection and returns the new source and
// selection (or null when the key should behave as usual), so the Node
// regression harness can exercise it without a DOM.
// See `tests/indent_runtime.js`.
(function (global) {
  'use strict';
  var UNIT = '  ';
  var OPENERS = '{[(';
  var CLOSERS = '}])';
  // Sequence frames may be opened by a keyword and closed with `end`
  // instead of braces (see docs/sequence-dsl.rst).
  var FRAMES = {
    sequence: {
      open: { loop: true, opt: true, par: true, alt: true, critical: true, 'break': true },
      mid: { 'else': true, and: true },
      close: { end: true }
    }
  };

  function lineStart(text, pos) { return text.lastIndexOf('\n', pos - 1) + 1; }
  function lineEnd(text, pos) {
    var end = text.indexOf('\n', pos);
    return end < 0 ? text.length : end;
  }
  function leading(line) { return /^[ \t]*/.exec(line)[0]; }
  function firstWord(line) {
    var match = /^\s*([A-Za-z_]+)\b/.exec(line);
    return match ? match[1] : '';
  }
  function outdent(indent) {
    if (indent.slice(-UNIT.length) === UNIT) return indent.slice(0, -UNIT.length);
    if (indent.slice(-1) === '\t') return indent.slice(0, -1);
    return indent.replace(/ {1,2}$/, '');
  }

  // Does this line open a keyword frame (`loop "x"` without a brace)?
  function opensFrame(line, frames) {
    if (!frames) return false;
    var word = firstWord(line);
    if (frames.mid[word]) return true;
    return !!frames.open[word] && line.indexOf('{') < 0;
  }

  // The text of a line with comments and strings blanked out, so brackets
  // inside them are not counted. `state` carries an open block comment or
  // triple-quoted string across lines.
  function code(line, state) {
    var out = '';
    var i = 0;
    while (i < line.length) {
      if (state.inside) {
        var close = line.indexOf(state.inside, i);
        if (close < 0) return out;
        i = close + state.inside.length;
        state.inside = null;
        continue;
      }
      var c = line[i];
      var two = line.substr(i, 2);
      if (c === '#' || two === '//') return out;
      if (two === '/*') { state.inside = '*/'; i += 2; continue; }
      if (c === '"' || c === "'") {
        if (line.substr(i, 3) === c + c + c) { state.inside = c + c + c; i += 3; continue; }
        var j = i + 1;
        while (j < line.length && !(line[j] === c && line[j - 1] !== '\\')) j++;
        i = j + 1;
        out += '""';
        continue;
      }
      out += c;
      i++;
    }
    return out;
  }

  function lastCode(line) {
    var stripped = code(line, {}).replace(/\s+$/, '');
    return stripped.slice(-1);
  }

  // Enter: keep the indentation, add a level after an opening bracket, and
  // put the cursor on its own line between a `{` and its `}`.
  function enter(text, start, end, type) {
    var ls = lineStart(text, start);
    var before = text.slice(ls, start);
    var indent = leading(before);
    var le = lineEnd(text, end);
    var after = text.slice(end, le);
    var skip = leading(after).length;
    var rest = after.slice(skip);
    var last = lastCode(before);
    var opens = OPENERS.indexOf(last) >= 0 || opensFrame(before, FRAMES[type]);
    var insert;
    var caret;
    if (opens) {
      var inner = indent + UNIT;
      insert = '\n' + inner;
      caret = start + insert.length;
      var opener = OPENERS.indexOf(last);
      if (opener >= 0 && rest[0] === CLOSERS[opener]) insert += '\n' + indent;
    } else {
      insert = '\n' + indent;
      caret = start + insert.length;
    }
    return {
      text: text.slice(0, start) + insert + text.slice(end + skip),
      start: caret,
      end: caret
    };
  }

  // A closing bracket typed as the first thing on a line moves the line one
  // level out, so it lines up with the line that opened the block.
  function close(text, start, end, ch) {
    if (start !== end) return null;
    var ls = lineStart(text, start);
    var before = text.slice(ls, start);
    if (!before.length || /\S/.test(before)) return null;
    var indent = outdent(before);
    var caret = ls + indent.length + 1;
    return { text: text.slice(0, ls) + indent + ch + text.slice(start), start: caret, end: caret };
  }

  // The first character of each line the selection touches. A selection
  // that ends at the start of a line does not include that line.
  function selectedLines(text, start, end) {
    var stop = end > start && text[end - 1] === '\n' ? end - 1 : end;
    var lines = [];
    var pos = lineStart(text, start);
    for (;;) {
      lines.push(pos);
      var next = text.indexOf('\n', pos);
      if (next < 0 || next >= stop) break;
      pos = next + 1;
    }
    return lines;
  }

  // Tab: two spaces at the cursor, or one level more on every selected line.
  function tab(text, start, end) {
    if (text.slice(start, end).indexOf('\n') < 0) {
      var caret = start + UNIT.length;
      return { text: text.slice(0, start) + UNIT + text.slice(end), start: caret, end: caret };
    }
    return shiftLines(text, start, end, 1);
  }

  // Shift+Tab: one level less on every line the selection touches.
  function untab(text, start, end) {
    return shiftLines(text, start, end, -1);
  }

  function shiftLines(text, start, end, direction) {
    var lines = selectedLines(text, start, end);
    var out = '';
    var from = 0;
    var newStart = start;
    var newEnd = end;
    var shift = 0;
    for (var k = 0; k < lines.length; k++) {
      var ls = lines[k];
      var line = text.slice(ls, lineEnd(text, ls));
      out += text.slice(from, ls);
      from = ls;
      var delta;
      if (direction > 0) {
        if (!line.length) continue;
        out += UNIT;
        delta = UNIT.length;
      } else {
        var indent = leading(line);
        var removed = indent.length - outdent(indent).length;
        from = ls + removed;
        delta = -removed;
      }
      if (k === 0) {
        // A selection that starts at the line start keeps the whole line.
        if (!(direction > 0 && start === ls && start !== end)) newStart = Math.max(ls, start + delta);
      }
      if (ls <= end) newEnd = Math.max(ls + shift, newEnd + delta);
      shift += delta;
    }
    out += text.slice(from);
    return { text: out, start: newStart, end: Math.max(newEnd, newStart) };
  }

  // Re-indent the whole source from its brackets (and, for a sequence, its
  // keyword frames). Lines inside block comments and triple-quoted strings
  // are left as they are; blank lines lose their whitespace.
  function reindent(text, type) {
    var frames = FRAMES[type];
    var lines = text.split('\n');
    var state = { inside: null };
    var depth = 0;
    var out = [];
    for (var k = 0; k < lines.length; k++) {
      var line = lines[k];
      var kept = !!state.inside;
      var body = kept ? line : line.replace(/^[ \t]+/, '').replace(/[ \t]+$/, '');
      var stripped = code(body, state);
      var level = depth;
      var lead = /^[\]})]*/.exec(stripped)[0].length;
      var word = kept ? "" : firstWord(body);
      if (frames && (frames.close[word] || frames.mid[word])) level -= 1;
      level = Math.max(0, level - lead);
      for (var i = 0; i < stripped.length; i++) {
        if (OPENERS.indexOf(stripped[i]) >= 0) depth++;
        else if (CLOSERS.indexOf(stripped[i]) >= 0) depth = Math.max(0, depth - 1);
      }
      if (frames && frames.close[word]) depth = Math.max(0, depth - 1);
      if (frames && frames.open[word] && stripped.indexOf('{') < 0) depth++;
      if (kept) out.push(line);
      else out.push(body.length ? new Array(level + 1).join(UNIT) + body : '');
    }
    return out.join('\n');
  }

  global.swimflowIndent = {
    enter: enter,
    close: close,
    tab: tab,
    untab: untab,
    reindent: reindent
  };
})(window);
</script>
<script>
// Session buffers: files that live only in this browser session.
//
// They are imported from the user's disk or created from scratch; the server
// never writes them, so they disappear with the tab. The logic is kept
// dependency-free and exposed on `window` so the Node regression harness can
// exercise it without a DOM. See `tests/session_runtime.js`.
(function (global) {
  'use strict';
  var STORAGE_KEY = 'swimflow.session';

  function has(store, key) {
    return Object.prototype.hasOwnProperty.call(store, key);
  }

  // The extension of a file name (`chat.seq` -> `seq`), or an empty string.
  function extensionOf(name) {
    var text = String(name || '');
    var base = text.split('/').pop() || '';
    var index = base.lastIndexOf('.');
    if (index <= 0) return '';
    return base.slice(index + 1).toLowerCase();
  }

  // Does the name belong to one of the extensions? The extensions come from
  // the diagram type, so the same session store holds every diagram type.
  function matchesExtension(name, extensions) {
    var list = extensions || [];
    if (!list.length) return false;
    var extension = extensionOf(name);
    if (!extension) return false;
    for (var i = 0; i < list.length; i++) {
      if (extension === String(list[i]).toLowerCase()) return true;
    }
    return false;
  }

  // The directory part of a relative path ('' for a file at the root).
  function dirOf(path) {
    var text = String(path || '');
    var index = text.lastIndexOf('/');
    return index < 0 ? '' : text.slice(0, index);
  }

  // Are two paths close enough that a `ref` between them may resolve?
  // A reference is resolved relative to the referring file, so the same
  // directory, an ancestor or a descendant directory are all relevant.
  function isRelated(a, b) {
    var da = dirOf(a);
    var db = dirOf(b);
    if (da === db || da === '' || db === '') return true;
    return da.indexOf(db + '/') === 0 || db.indexOf(da + '/') === 0;
  }

  function list(store) {
    return Object.keys(store).sort();
  }

  // A name that is not taken yet (`name.diag`, `name-2.diag`, …).
  function uniqueName(store, name) {
    var wanted = name || 'untitled.diag';
    if (!has(store, wanted)) return wanted;
    var extension = extensionOf(wanted);
    var suffix = extension ? '.' + extension : '';
    var base = extension ? wanted.slice(0, wanted.length - extension.length - 1) : wanted;
    var index = 2;
    while (has(store, base + '-' + index + suffix)) index++;
    return base + '-' + index + suffix;
  }

  function create(store, template, name) {
    var path = uniqueName(store, name);
    store[path] = template == null ? '' : String(template);
    return path;
  }

  function add(store, path, content) {
    store[path] = content == null ? '' : String(content);
    return path;
  }

  function remove(store, path) {
    if (!has(store, path)) return false;
    delete store[path];
    return true;
  }

  // Rename a buffer; refuses to overwrite an existing one.
  function rename(store, from, to) {
    if (!to || to === from || !has(store, from) || has(store, to)) return null;
    var content = store[from];
    delete store[from];
    store[to] = content;
    return to;
  }

  // Persist the session; storage may be unavailable or full, in which case
  // the buffers simply stay in memory.
  function save(store, storage) {
    try {
      storage.setItem(STORAGE_KEY, JSON.stringify(store));
      return true;
    } catch (error) {
      return false;
    }
  }

  function load(storage) {
    var store = {};
    try {
      var raw = storage.getItem(STORAGE_KEY);
      if (!raw) return store;
      var parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return store;
      Object.keys(parsed).forEach(function (key) {
        if (typeof parsed[key] === 'string') store[key] = parsed[key];
      });
    } catch (error) {
      return {};
    }
    return store;
  }

  // Encode the render/export payload: the edited source plus the session
  // files that may be referenced by it.
  function encodeBody(source, files) {
    var parts = ['source=' + encodeURIComponent(source == null ? '' : source)];
    for (var i = 0; i < (files || []).length; i++) {
      parts.push('file:' + encodeURIComponent(files[i].path) + '=' + encodeURIComponent(files[i].content));
    }
    return parts.join('&');
  }

  global.swimflowSession = {
    STORAGE_KEY: STORAGE_KEY,
    extensionOf: extensionOf,
    matchesExtension: matchesExtension,
    dirOf: dirOf,
    isRelated: isRelated,
    list: list,
    uniqueName: uniqueName,
    create: create,
    add: add,
    remove: remove,
    rename: rename,
    save: save,
    load: load,
    encodeBody: encodeBody
  };
})(window);
</script>
<script>
(function () {
  'use strict';
  var config = {
    root: __ROOT_JSON__,
    debounce: __DEBOUNCE__,
    types: __TYPES_JSON__
  };
  var typeTabs = document.getElementById('type-tabs');
  var typeButton = document.getElementById('type-button');
  var typeLabel = document.getElementById('type-label');
  var sessionTree = document.getElementById('session-tree');
  var sessionBox = document.getElementById('session');
  var filter = document.getElementById('filter');
  var source = document.getElementById('source');
  var reindentButton = document.getElementById('reindent');
  var highlight = document.getElementById('highlight');
  var preview = document.getElementById('preview');
  var status = document.getElementById('status');
  var pathLabel = document.getElementById('path');
  var download = document.getElementById('download');
  // The bar shows the path relative to the served directory; the absolute
  // path stays available as a tooltip.
  var rootLabel = config.root.replace(/\/+$/, '').split('/').pop() || config.root;
  var formatButton = document.getElementById('format-button');
  var formatMenu = document.getElementById('format-menu');
  var formatLabel = document.getElementById('format-label');
  // The chosen export format: 'source' stands for the source of the type
  // that is open (.diag, .seq, …), so the choice survives a type switch.
  var FORMAT_KEY = 'swimflow.format';
  var exportFormat = 'svg';
  try { exportFormat = localStorage.getItem(FORMAT_KEY) || 'svg'; } catch (error) { /* ignore */ }
  var newButton = document.getElementById('new');
  var importInput = document.getElementById('import');
  var importFolderInput = document.getElementById('import-folder');
  var panes = document.querySelector('.panes');
  var divider = document.getElementById('divider');
  var previewToggle = document.getElementById('preview-toggle');
  var current = null;
  var currentIsSession = false;
  var activeType = config.types.length ? config.types[0].name : '';
  var timer = null;
  var lastRendered = null;
  var SPLIT_KEY = 'swimflow.split';
  var DEFAULT_SPLIT = 0.45;
  var split = DEFAULT_SPLIT;
  try {
    var stored = parseFloat(localStorage.getItem(SPLIT_KEY));
    if (stored > 0.1 && stored < 0.9) split = stored;
  } catch (error) { /* localStorage may be unavailable */ }

  // Session buffers: imported from the user's disk or created here. They
  // live in the browser only — the server never writes them to disk.
  var storage = (function () {
    try {
      var probe = window.sessionStorage;
      probe.setItem('swimflow.probe', '1');
      probe.removeItem('swimflow.probe');
      return probe;
    } catch (error) {
      return {
        getItem: function () { return null; },
        setItem: function () { },
        removeItem: function () { }
      };
    }
  })();
  var session = window.swimflowSession.load(storage);

  // --- diagram types -----------------------------------------------------

  // The catalog comes from the server: every registered diagram type with
  // its extensions, its source extension and a starter template.
  function typeInfo(name) {
    for (var i = 0; i < config.types.length; i++) {
      if (config.types[i].name === name) return config.types[i];
    }
    return null;
  }

  function activeInfo() {
    return typeInfo(activeType);
  }

  // The type that owns a path, decided by its extension.
  function typeForPath(path) {
    var extension = window.swimflowSession.extensionOf(path);
    if (!extension) return null;
    for (var i = 0; i < config.types.length; i++) {
      var info = config.types[i];
      for (var j = 0; j < info.extensions.length; j++) {
        if (String(info.extensions[j]).toLowerCase() === extension) return info.name;
      }
    }
    return null;
  }

  // The file tree of a type.
  function treePanel(name) {
    return document.getElementById('tree-' + name);
  }

  function acceptList() {
    var info = activeInfo();
    if (!info) return '';
    var parts = [];
    for (var i = 0; i < info.extensions.length; i++) parts.push('.' + info.extensions[i]);
    return parts.join(',');
  }

  // Switch to another diagram type: the tree, the syntax highlighting, the
  // export formats and the session list all follow.
  function setType(name, keepFile) {
    if (!typeInfo(name)) return;
    activeType = name;

    if (typeTabs) {
      var tabs = typeTabs.querySelectorAll('.type-tab');
      for (var i = 0; i < tabs.length; i++) {
        var selected = tabs[i].getAttribute('data-type') === name;
        tabs[i].setAttribute('aria-selected', selected ? 'true' : 'false');
        if (selected && typeLabel) typeLabel.textContent = tabs[i].textContent;
      }
    }

    for (var t = 0; t < config.types.length; t++) {
      var panel = treePanel(config.types[t].name);
      if (panel) panel.hidden = config.types[t].name !== name;
    }

    var info = activeInfo();
    source.placeholder = 'Select a .' + info.source + ' file…';
    updateFormatOptions();
    importInput.setAttribute('accept', acceptList());
    importFolderInput.setAttribute('accept', acceptList());
    updateHighlight();
    renderSession();
    applyFilter();

    // A file of another type does not belong to this tab.
    if (!keepFile && current && typeForPath(current) !== name) closeFile();
  }

  // The export format of the current source; it depends on the type of the
  // file that is open.
  function sourceFormat() {
    var info = typeInfo(currentType()) || activeInfo();
    return info ? info.source : 'diag';
  }

  function chosenFormat() {
    return exportFormat === 'source' ? sourceFormat() : exportFormat;
  }

  // Show the chosen format on the export button and tick it in the menu.
  function updateFormatOptions() {
    var info = activeInfo();
    var option = document.getElementById('format-source');
    if (option && info) {
      option.setAttribute('data-format', info.source);
      option.textContent = '.' + info.source + ' source';
    }
    if (!formatMenu) return;
    var items = formatMenu.querySelectorAll('[data-format]');
    var known = exportFormat === 'source';
    for (var i = 0; i < items.length; i++) {
      var isSource = items[i].id === 'format-source';
      var on = isSource ? exportFormat === 'source' : items[i].getAttribute('data-format') === exportFormat;
      if (on) known = true;
      items[i].setAttribute('aria-checked', on ? 'true' : 'false');
      if (on && formatLabel) formatLabel.textContent = isSource ? '.' + sourceFormat() : items[i].textContent.replace(' bundle', '');
    }
    if (!known) { exportFormat = 'svg'; updateFormatOptions(); }
  }


  function setPath(path, isSession) {
    if (!path) {
      pathLabel.textContent = rootLabel;
      pathLabel.title = config.root;
      return;
    }
    var suffix = isSession ? ' (session)' : '';
    pathLabel.textContent = path + suffix;
    pathLabel.title = config.root.replace(/\/+$/, '') + '/' + path + suffix;
  }

  function closeFile() {
    current = null;
    currentIsSession = false;
    source.value = '';
    source.disabled = true;
    download.disabled = true;
    reindentButton.disabled = true;
    preview.srcdoc = '';
    lastRendered = null;
    setPath(null);
    markActive(null, false);
    setStatus('');
  }

  function applySplit() {
    panes.style.setProperty('--split', (split * 100) + '%');
  }

  function saveSplit() {
    try { localStorage.setItem(SPLIT_KEY, split.toFixed(4)); } catch (error) { /* ignore */ }
  }

  function setSplit(value) {
    if (value < 0.15) value = 0.15;
    if (value > 0.85) value = 0.85;
    split = value;
    applySplit();
    saveSplit();
  }

  applySplit();

  function encode(path) { return encodeURIComponent(path); }

  // The <textarea> is transparent and stacked on a <pre> that mirrors its text
  // with colour spans; both layers are kept aligned by size and scroll sync.
  function syncHighlightPadding() {
    // Reserve the textarea's scrollbar width so the two layers wrap alike.
    // Keep the 16 in step with the 1rem padding of #source and #highlight.
    var scrollbar = source.offsetWidth - source.clientWidth;
    highlight.style.paddingRight = (16 + (scrollbar > 0 ? scrollbar : 0)) + 'px';
  }

  function updateHighlight() {
    highlight.innerHTML = window.swimflowHighlight(source.value, activeType);
    syncHighlightPadding();
    syncHighlightScroll();
  }

  function syncHighlightScroll() {
    highlight.scrollTop = source.scrollTop;
    highlight.scrollLeft = source.scrollLeft;
  }

  function setStatus(text, bad) {
    status.textContent = text || '';
    status.className = bad ? 'status bad' : 'status';
  }

  function markActive(path, isSession) {
    var panel = treePanel(activeType);
    if (panel) {
      var links = panel.querySelectorAll('a[data-path]');
      for (var i = 0; i < links.length; i++) {
        var link = links[i];
        var active = !isSession && link.getAttribute('data-path') === path;
        link.classList.toggle('active', active);
        if (active) {
          var details = link.closest('details');
          while (details) {
            details.open = true;
            details = details.parentElement ? details.parentElement.closest('details') : null;
          }
        }
      }
    }
    var sessionLinks = sessionTree.querySelectorAll('a[data-session]');
    for (var j = 0; j < sessionLinks.length; j++) {
      var sessionLink = sessionLinks[j];
      sessionLink.classList.toggle('active', !!isSession && sessionLink.getAttribute('data-session') === path);
    }
  }

  function errorPage(message) {
    function esc(value) {
      return String(value).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    }
    return '<!DOCTYPE html><html><head><meta charset="utf-8"><style>' +
      'body{font-family:system-ui,sans-serif;margin:2rem;color:#b91c1c}' +
      'pre{white-space:pre-wrap;background:#fef2f2;padding:1rem;border-radius:.5rem;color:#7f1d1d}' +
      '</style></head><body><h1>Could not render</h1><pre>' + esc(message) + '</pre></body></html>';
  }

  // The session files that may be referenced by the current diagram: the
  // ones in the same directory (or an ancestor/descendant of it).
  function sessionFiles() {
    var files = [];
    var paths = window.swimflowSession.list(session);
    for (var i = 0; i < paths.length; i++) {
      var path = paths[i];
      if (!window.swimflowSession.isRelated(path, current)) continue;
      // A file on disk wins over a session file of the same name.
      if (path === current && !currentIsSession) continue;
      files.push({
        path: path,
        content: path === current ? source.value : session[path]
      });
    }
    return files;
  }

  function requestBody() {
    return window.swimflowSession.encodeBody(source.value, sessionFiles());
  }

  // The type of the file that is open; it is the type of the active tab.
  function currentType() {
    return typeForPath(current) || activeType;
  }

  function renderNow() {
    if (!current) return;
    var payload = requestBody();
    if (payload === lastRendered) return;
    setStatus('rendering…');
    fetch('/api/render?path=' + encode(current) + '&type=' + encode(currentType()), {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=utf-8' },
      body: payload
    }).then(function (response) {
      return response.text().then(function (text) {
        if (!response.ok) throw new Error(text || ('HTTP ' + response.status));
        return text;
      });
    }).then(function (html) {
      preview.srcdoc = html;
      lastRendered = payload;
      setStatus('rendered');
    }).catch(function (error) {
      preview.srcdoc = errorPage(error && error.message ? error.message : error);
      setStatus('render error', true);
    });
  }

  function scheduleRender() {
    setStatus('edited');
    if (timer) clearTimeout(timer);
    timer = setTimeout(renderNow, config.debounce);
  }

  function hashFor(path, isSession) {
    return isSession ? '#session:' + encode(path) : '#' + encode(path);
  }

  function afterLoad() {
    source.disabled = false;
    download.disabled = false;
    reindentButton.disabled = false;
    updateHighlight();
    lastRendered = null;
    history.replaceState(null, '', hashFor(current, currentIsSession));
    renderNow();
  }

  function load(path, isSession) {
    if (!path) return;
    if (isSession && !Object.prototype.hasOwnProperty.call(session, path)) {
      setStatus('the session file is gone', true);
      return;
    }
    // Opening a file switches to the tab of its type.
    var type = typeForPath(path);
    if (type && type !== activeType) setType(type, true);
    current = path;
    currentIsSession = !!isSession;
    markActive(path, currentIsSession);
    setPath(path, currentIsSession);
    if (currentIsSession) {
      setStatus('loading…');
      source.value = session[path];
      afterLoad();
      return;
    }
    setStatus('loading…');
    fetch('/api/source?path=' + encode(path)).then(function (response) {
      if (!response.ok) throw new Error('HTTP ' + response.status);
      return response.text();
    }).then(function (text) {
      source.value = text;
      afterLoad();
    }).catch(function (error) {
      setStatus('cannot load: ' + error.message, true);
    });
  }

  function pathFromHash() {
    var raw = location.hash.replace(/^#/, '');
    if (!raw) return null;
    if (raw.indexOf('session:') === 0) {
      var rest = raw.slice(8);
      try { return { path: decodeURIComponent(rest), isSession: true }; }
      catch (error) { return { path: rest, isSession: true }; }
    }
    try { return { path: decodeURIComponent(raw), isSession: false }; }
    catch (error) { return { path: raw, isSession: false }; }
  }

  function filenameFromDisposition(header, fallback) {
    if (!header) return fallback;
    var match = /filename="?([^";]+)"?/.exec(header);
    return match ? match[1] : fallback;
  }

  function fallbackName(path, format) {
    var stem = (path.split('/').pop() || 'diagram').replace(/\.[^.]*$/, '');
    return stem + '.' + format;
  }

  // What the preview shows right now: the open diagram and the state of the
  // interactive types (folded tree branches, hidden manifest rows, treemap
  // values, a sunburst focus). The export reproduces it, so the downloaded
  // file looks like the screen. The preview is a same-origin `srcdoc` frame;
  // when it cannot be read (or shows an error page) the export is the plain
  // render of the source.
  function viewBody() {
    var parts = [];
    try {
      var doc = preview.contentDocument;
      if (!doc) return '';
      var active = doc.querySelector('.swimflow-diagram.is-active');
      if (active) {
        parts.push('view:active=' + encodeURIComponent(active.getAttribute('data-diagram') || ''));
      }
      var sections = doc.querySelectorAll('.swimflow-diagram');
      for (var i = 0; i < sections.length; i++) {
        var nodes = sections[i].querySelectorAll('.tree-node');
        if (!nodes.length) continue;
        var folded = [];
        for (var j = 0; j < nodes.length; j++) {
          if (nodes[j].getAttribute('data-collapsed') === '1') {
            folded.push((nodes[j].getAttribute('data-id') || '').slice(1));
          }
        }
        parts.push('view:collapsed:' + encodeURIComponent(sections[i].getAttribute('data-diagram') || '') +
          '=' + folded.join(','));
        // A tree whose fold circles were hidden (src/plugin/tree/runtime.js)
        // downloads without them.
        var group = sections[i].querySelector('.swimflow-tree');
        if (group && group.getAttribute('data-folding-hidden') === '1') {
          parts.push('view:hidden:' + encodeURIComponent(sections[i].getAttribute('data-diagram') || '') +
            '=folding');
        }
      }
      // A manifest keeps what is hidden on its section (see
      // src/plugin/manifest/runtime.js); the column, row or cell filter becomes `only:cN` / `only:rN` (both for a cell).
      for (var k = 0; k < sections.length; k++) {
        var manifest = sections[k].querySelector('.swimflow-manifest');
        if (!manifest) continue;
        // Before the first click the manifest shows its defaults (`hidemarks`).
        var hidden = sections[k].getAttribute('data-manifest-hidden');
        if (hidden === null) hidden = manifest.getAttribute('data-hidden-default') || '';
        var tokens = hidden.split(' ').filter(Boolean);
        var only = sections[k].getAttribute('data-manifest-filter');
        if (only) {
          var filters = only.split(' ').filter(Boolean);
          for (var f = 0; f < filters.length; f++) tokens.push('only:' + filters[f]);
        }
        parts.push('view:hidden:' + encodeURIComponent(sections[k].getAttribute('data-diagram') || '') +
          '=' + encodeURIComponent(tokens.join(',')));
      }
      // A treemap whose values were hidden with the toggle (see
      // src/plugin/treemap/runtime.js) downloads without them.
      for (var t = 0; t < sections.length; t++) {
        var values = sections[t].querySelector('.treemap-value');
        if (!values) continue;
        parts.push('view:hidden:' + encodeURIComponent(sections[t].getAttribute('data-diagram') || '') +
          '=' + (values.getAttribute('display') === 'none' ? 'values' : ''));
      }
      // A sunburst drilled into a segment (see src/plugin/sunburst/runtime.js)
      // downloads with that segment as the center.
      for (var u = 0; u < sections.length; u++) {
        var sunburst = sections[u].querySelector('.swimflow-sunburst');
        if (!sunburst) continue;
        var focus = sunburst.getAttribute('data-focus') || '';
        if (focus && focus !== 'n0') {
          parts.push('view:focus:' + encodeURIComponent(sections[u].getAttribute('data-diagram') || '') +
            '=' + focus.slice(1));
        }
      }
      // A gantt chart keeps the hidden items, the time zoom and the critical
      // path on its section and the folded lanes on their rows (see
      // src/plugin/gantt/runtime.js).
      for (var g = 0; g < sections.length; g++) {
        var gantt = sections[g].querySelector('.swimflow-gantt');
        if (!gantt) continue;
        var ganttKey = encodeURIComponent(sections[g].getAttribute('data-diagram') || '');
        var lanes = sections[g].querySelectorAll('.gantt-lane');
        var foldedLanes = [];
        for (var h = 0; h < lanes.length; h++) {
          if (lanes[h].getAttribute('data-collapsed') === '1') {
            foldedLanes.push((lanes[h].getAttribute('data-id') || '').slice(1));
          }
        }
        parts.push('view:collapsed:' + ganttKey + '=' + foldedLanes.join(','));
        var state = sections[g].getAttribute('data-gantt-hidden');
        if (state === null) state = gantt.getAttribute('data-hidden-default') || '';
        parts.push('view:hidden:' + ganttKey + '=' +
          encodeURIComponent(state.split(' ').filter(Boolean).join(',')));
      }
    } catch (error) {
      return '';
    }
    return parts.length ? '&' + parts.join('&') : '';
  }

  function downloadExport(format) {
    if (!current) return;
    setStatus('exporting ' + format + '…');
    fetch('/api/export?path=' + encode(current) + '&format=' + encode(format) +
      '&type=' + encode(currentType()), {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=utf-8' },
      body: requestBody() + viewBody()
    }).then(function (response) {
      if (!response.ok) {
        return response.text().then(function (text) {
          throw new Error(text || ('HTTP ' + response.status));
        });
      }
      var name = filenameFromDisposition(
        response.headers.get('Content-Disposition'),
        fallbackName(current, format)
      );
      return response.blob().then(function (blob) { return { blob: blob, name: name }; });
    }).then(function (result) {
      var url = URL.createObjectURL(result.blob);
      var anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = result.name;
      document.body.appendChild(anchor);
      anchor.click();
      document.body.removeChild(anchor);
      setTimeout(function () { URL.revokeObjectURL(url); }, 0);
      setStatus('exported ' + result.name);
    }).catch(function (error) {
      setStatus('export error: ' + (error && error.message ? error.message : error), true);
    });
  }

  // --- session buffers ---------------------------------------------------

  function persistSession() {
    window.swimflowSession.save(session, storage);
  }

  // The session files of the active type; the other types have their own tab.
  function sessionPaths() {
    var info = activeInfo();
    var paths = window.swimflowSession.list(session);
    if (!info) return [];
    var out = [];
    for (var i = 0; i < paths.length; i++) {
      if (window.swimflowSession.matchesExtension(paths[i], info.extensions)) out.push(paths[i]);
    }
    return out;
  }

  function renderSession() {
    var paths = sessionPaths();
    sessionBox.hidden = paths.length === 0;
    sessionTree.innerHTML = '';
    for (var i = 0; i < paths.length; i++) {
      var path = paths[i];
      var item = document.createElement('li');
      item.className = 'file session-file';

      var link = document.createElement('a');
      link.href = '#';
      link.setAttribute('data-session', path);
      link.textContent = path;
      link.title = path + ' (double-click to rename)';

      var remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'remove';
      remove.setAttribute('data-remove', path);
      remove.title = 'Remove from this session';
      remove.setAttribute('aria-label', 'Remove ' + path + ' from this session');
      remove.textContent = '×';

      item.appendChild(link);
      item.appendChild(remove);
      sessionTree.appendChild(item);
    }
  }

  function readFile(file) {
    return new Promise(function (resolve, reject) {
      var reader = new FileReader();
      reader.onload = function () { resolve(String(reader.result)); };
      reader.onerror = function () { reject(reader.error || new Error('cannot read file')); };
      reader.readAsText(file);
    });
  }

  function importFiles(fileList) {
    var info = activeInfo();
    var entries = [];
    for (var i = 0; i < fileList.length; i++) {
      var file = fileList[i];
      var path = file.webkitRelativePath || file.name;
      if (!window.swimflowSession.matchesExtension(path, info.extensions)) continue;
      entries.push({ path: path, file: file });
    }
    if (!entries.length) {
      setStatus('no ' + (info ? '.' + info.source : 'diagram') + ' files selected', true);
      return;
    }
    var done = 0;
    var failed = 0;
    var first = null;
    function finish() {
      done++;
      if (done < entries.length) return;
      persistSession();
      renderSession();
      var imported = entries.length - failed;
      var message = 'imported ' + imported + ' file' + (imported === 1 ? '' : 's');
      if (failed) message += ', ' + failed + ' unreadable';
      setStatus(message, failed > 0);
      // Open the first imported file when nothing is open yet.
      if (!current && first) load(first, true);
    }
    entries.forEach(function (entry) {
      readFile(entry.file).then(function (text) {
        window.swimflowSession.add(session, entry.path, text);
        if (!first) first = entry.path;
        finish();
      }).catch(function () {
        failed++;
        finish();
      });
    });
  }

  // --- events ------------------------------------------------------------

  // The type picker: a button that shows the current type and opens the list
  // of all of them, so the bar stays short however many types there are.
  function typeMenuOpen() { return !!typeButton && typeButton.getAttribute('aria-expanded') === 'true'; }

  function openTypeMenu(open, focusSelected) {
    if (!typeButton) return;
    typeButton.setAttribute('aria-expanded', open ? 'true' : 'false');
    typeTabs.hidden = !open;
    if (!open) return;
    var tabs = typeTabs.querySelectorAll('.type-tab');
    for (var i = 0; i < tabs.length; i++) {
      if (focusSelected && tabs[i].getAttribute('data-type') === activeType && tabs[i].focus) tabs[i].focus();
    }
  }

  if (typeButton) {
    typeButton.addEventListener('click', function (event) {
      event.preventDefault();
      openTypeMenu(!typeMenuOpen(), true);
    });
    typeButton.addEventListener('keydown', function (event) {
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      event.preventDefault();
      openTypeMenu(true, true);
    });
    document.addEventListener('click', function (event) {
      var target = event.target;
      if (!typeMenuOpen() || !target || !target.closest) return;
      if (!target.closest('.type-picker')) openTypeMenu(false);
    });
  }

  // The type tabs.
  typeTabs.addEventListener('click', function (event) {
    var target = event.target;
    var tab = target && target.closest ? target.closest('.type-tab') : null;
    if (!tab) return;
    event.preventDefault();
    openTypeMenu(false);
    var name = tab.getAttribute('data-type');
    if (!name || name === activeType) return;
    setType(name);
    // Open the first file of the new type, if there is one.
    var panel = treePanel(name);
    var first = panel ? panel.querySelector('a[data-path]') : null;
    if (first) load(first.getAttribute('data-path'), false);
  });

  // Arrow keys move through the list (the choice is made with Enter or a
  // click); Escape closes it and gives the focus back to the button.
  typeTabs.addEventListener('keydown', function (event) {
    if (event.key === 'Escape') {
      event.preventDefault();
      openTypeMenu(false);
      if (typeButton && typeButton.focus) typeButton.focus();
      return;
    }
    var down = event.key === 'ArrowDown' || event.key === 'ArrowRight';
    var up = event.key === 'ArrowUp' || event.key === 'ArrowLeft';
    if (!down && !up) return;
    var tabs = typeTabs.querySelectorAll('.type-tab');
    if (!tabs.length) return;
    var index = 0;
    for (var i = 0; i < tabs.length; i++) {
      if (document.activeElement === tabs[i]) index = i;
      else if (!document.activeElement && tabs[i].getAttribute('data-type') === activeType) index = i;
    }
    var next = down ? (index + 1) % tabs.length : (index - 1 + tabs.length) % tabs.length;
    event.preventDefault();
    tabs[next].focus();
  });

  document.getElementById('tree').addEventListener('click', function (event) {
    var anchor = event.target && event.target.closest ? event.target.closest('a[data-path]') : null;
    if (!anchor) return;
    event.preventDefault();
    load(anchor.getAttribute('data-path'), false);
  });

  sessionTree.addEventListener('click', function (event) {
    var target = event.target;
    if (!target || !target.closest) return;
    var remove = target.closest('button[data-remove]');
    if (remove) {
      event.preventDefault();
      var removed = remove.getAttribute('data-remove');
      window.swimflowSession.remove(session, removed);
      persistSession();
      renderSession();
      if (currentIsSession && current === removed) {
        current = null;
        currentIsSession = false;
      }
      setStatus('removed ' + removed);
      return;
    }
    var link = target.closest('a[data-session]');
    if (!link) return;
    event.preventDefault();
    load(link.getAttribute('data-session'), true);
  });

  sessionTree.addEventListener('dblclick', function (event) {
    var target = event.target;
    if (!target || !target.closest) return;
    var link = target.closest('a[data-session]');
    if (!link) return;
    var path = link.getAttribute('data-session');
    var next = window.prompt('Rename file', path);
    if (next === null) return;
    next = next.trim();
    if (!next) return;
    var info = activeInfo();
    if (!window.swimflowSession.matchesExtension(next, info.extensions)) {
      setStatus('keep the .' + info.source + ' extension', true);
      return;
    }
    var renamed = window.swimflowSession.rename(session, path, next);
    if (!renamed) {
      setStatus('cannot rename to ' + next, true);
      return;
    }
    persistSession();
    renderSession();
    if (currentIsSession && current === path) load(renamed, true);
  });

  newButton.addEventListener('click', function () {
    var info = activeInfo();
    var path = window.swimflowSession.create(session, info.template, 'untitled.' + info.source);
    persistSession();
    renderSession();
    load(path, true);
  });

  importInput.addEventListener('change', function () {
    importFiles(importInput.files);
    importInput.value = '';
  });

  importFolderInput.addEventListener('change', function () {
    importFiles(importFolderInput.files);
    importFolderInput.value = '';
  });

  function filterItems(container, needle) {
    var items = container.querySelectorAll('li.file');
    for (var i = 0; i < items.length; i++) {
      var match = !needle || items[i].textContent.toLowerCase().indexOf(needle) >= 0;
      items[i].style.display = match ? '' : 'none';
    }
  }

  function applyFilter() {
    var needle = filter.value.toLowerCase();
    var panel = treePanel(activeType);
    if (panel) filterItems(panel, needle);
    filterItems(sessionTree, needle);
  }

  filter.addEventListener('input', applyFilter);

  source.addEventListener('input', function () {
    updateHighlight();
    if (currentIsSession && current) {
      // Keep the session copy in sync so exports and references see the edit.
      session[current] = source.value;
      persistSession();
    }
    scheduleRender();
  });
  source.addEventListener('scroll', syncHighlightScroll);
  download.addEventListener('click', function () { downloadExport(chosenFormat()); });

  // The format menu next to the export button: choosing a format only makes
  // it the button's default; the button itself downloads.
  function formatMenuOpen() { return !!formatButton && formatButton.getAttribute('aria-expanded') === 'true'; }
  function openFormatMenu(open) {
    if (!formatButton || !formatMenu) return;
    formatButton.setAttribute('aria-expanded', open ? 'true' : 'false');
    formatMenu.hidden = !open;
    if (!open) return;
    var checked = formatMenu.querySelector('[aria-checked="true"]');
    if (checked && checked.focus) checked.focus();
  }
  if (formatButton && formatMenu) {
    formatButton.addEventListener('click', function (event) {
      event.preventDefault();
      openFormatMenu(!formatMenuOpen());
    });
    formatMenu.addEventListener('click', function (event) {
      var target = event.target;
      var item = target && target.closest ? target.closest('[data-format]') : null;
      if (!item) return;
      event.preventDefault();
      exportFormat = item.id === 'format-source' ? 'source' : item.getAttribute('data-format');
      try { localStorage.setItem(FORMAT_KEY, exportFormat); } catch (error) { /* ignore */ }
      updateFormatOptions();
      openFormatMenu(false);
      if (download.focus) download.focus();
    });
    formatMenu.addEventListener('keydown', function (event) {
      var items = formatMenu.querySelectorAll('[data-format]');
      if (event.key === 'Escape') {
        event.preventDefault();
        if (event.stopPropagation) event.stopPropagation();
        openFormatMenu(false);
        if (formatButton.focus) formatButton.focus();
        return;
      }
      var down = event.key === 'ArrowDown';
      if (!down && event.key !== 'ArrowUp') return;
      event.preventDefault();
      var index = 0;
      for (var i = 0; i < items.length; i++) if (document.activeElement === items[i]) index = i;
      var next = items[(index + (down ? 1 : items.length - 1)) % items.length];
      if (next && next.focus) next.focus();
    });
    document.addEventListener('click', function (event) {
      var target = event.target;
      if (!formatMenuOpen() || !target || !target.closest) return;
      if (!target.closest('.export')) openFormatMenu(false);
    });
  }
  updateFormatOptions();

  divider.addEventListener('pointerdown', function (event) {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    event.preventDefault();
    document.body.classList.add('splitting');
    try { divider.setPointerCapture(event.pointerId); } catch (error) { /* ignore */ }
    setSplit((event.clientX - panes.getBoundingClientRect().left) / panes.getBoundingClientRect().width);
  });

  divider.addEventListener('pointermove', function (event) {
    if (!document.body.classList.contains('splitting')) return;
    var rect = panes.getBoundingClientRect();
    if (!rect.width) return;
    setSplit((event.clientX - rect.left) / rect.width);
  });

  function endSplit() {
    document.body.classList.remove('splitting');
    saveSplit();
  }

  divider.addEventListener('pointerup', endSplit);
  divider.addEventListener('pointercancel', endSplit);
  divider.addEventListener('lostpointercapture', endSplit);
  divider.addEventListener('dblclick', function () { setSplit(DEFAULT_SPLIT); });

  divider.addEventListener('keydown', function (event) {
    var step = event.shiftKey ? 0.1 : 0.02;
    var next;
    if (event.key === 'ArrowLeft') next = split - step;
    else if (event.key === 'ArrowRight') next = split + step;
    else if (event.key === 'Home') next = 0.15;
    else if (event.key === 'End') next = 0.85;
    else if (event.key === 'Enter' || event.key === ' ') next = DEFAULT_SPLIT;
    else return;
    event.preventDefault();
    setSplit(next);
  });

  // The file list can be hidden so the editor and preview get the width.
  var sidebarToggle = document.getElementById('sidebar-toggle');
  var SIDEBAR_KEY = 'swimflow.sidebar';
  function setSidebar(visible) {
    if (!sidebarToggle || !document.body || !document.body.classList) return;
    document.body.classList.toggle('no-sidebar', !visible);
    sidebarToggle.setAttribute('aria-expanded', visible ? 'true' : 'false');
    try { localStorage.setItem(SIDEBAR_KEY, visible ? 'shown' : 'hidden'); } catch (error) { /* ignore */ }
  }
  function toggleSidebar() {
    setSidebar(document.body.classList.contains('no-sidebar'));
  }
  if (sidebarToggle) {
    var sidebarStored = null;
    try { sidebarStored = localStorage.getItem(SIDEBAR_KEY); } catch (error) { /* ignore */ }
    if (sidebarStored === 'hidden') setSidebar(false);
    sidebarToggle.addEventListener('click', toggleSidebar);
  }

  // The preview can fill the window below the bar, so a large diagram gets
  // the whole viewport without hiding the controls.
  var PREVIEW_KEY = 'swimflow.preview';
  function setPreviewExpanded(expanded) {
    if (!previewToggle || !document.body || !document.body.classList) return;
    document.body.classList.toggle('preview-expanded', expanded);
    previewToggle.setAttribute('aria-pressed', expanded ? 'true' : 'false');
    previewToggle.setAttribute('aria-label', expanded ? 'Restore preview' : 'Expand preview');
    previewToggle.title = expanded
      ? 'Restore the editor and the rendered preview'
      : 'Expand the rendered preview to the window';
    previewToggle.textContent = expanded ? 'Restore' : 'Expand';
    try { localStorage.setItem(PREVIEW_KEY, expanded ? 'expanded' : 'split'); } catch (error) { /* ignore */ }
  }
  function togglePreviewExpanded() {
    setPreviewExpanded(!document.body.classList.contains('preview-expanded'));
  }
  if (previewToggle) {
    var previewStored = null;
    try { previewStored = localStorage.getItem(PREVIEW_KEY); } catch (error) { /* ignore */ }
    if (previewStored === 'expanded') setPreviewExpanded(true);
    previewToggle.addEventListener('click', togglePreviewExpanded);
  }

  document.addEventListener('keydown', function (event) {
    if (event.key === 'Escape' && previewToggle &&
        document.body.classList.contains('preview-expanded')) {
      event.preventDefault();
      setPreviewExpanded(false);
    } else if (sidebarToggle && (event.ctrlKey || event.metaKey) && event.key === 'b') {
      event.preventDefault();
      toggleSidebar();
    } else if ((event.ctrlKey || event.metaKey) && event.key === 's') {
      // The server never writes files; export the current source instead.
      // Ctrl+S always downloads the editable source, regardless of the picker.
      event.preventDefault();
      downloadExport(sourceFormat());
    } else if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
      event.preventDefault();
      renderNow();
    }
  });

  // Replace the textarea's text with `next`, touching only the part that
  // changed. `insertText` keeps the browser's undo history and fires the
  // `input` event that re-highlights, syncs the session and re-renders.
  function applyEdit(next, start, end) {
    var text = source.value;
    if (next !== text) {
      var head = 0;
      var limit = Math.min(text.length, next.length);
      while (head < limit && text[head] === next[head]) head++;
      var tail = 0;
      while (tail < limit - head &&
             text[text.length - 1 - tail] === next[next.length - 1 - tail]) tail++;
      var inserted = next.slice(head, next.length - tail);
      source.focus();
      source.setSelectionRange(head, text.length - tail);
      var done = false;
      try { done = document.execCommand('insertText', false, inserted); } catch (error) { done = false; }
      if (!done || source.value !== next) {
        source.value = next;
        source.dispatchEvent(new Event('input'));
      }
    }
    source.setSelectionRange(start, end);
  }

  source.addEventListener('keydown', function (event) {
    if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    var indent = window.swimflowIndent;
    var text = source.value;
    var start = source.selectionStart;
    var end = source.selectionEnd;
    var edit = null;
    if (event.key === 'Tab') {
      edit = event.shiftKey ? indent.untab(text, start, end) : indent.tab(text, start, end);
      // Tab never leaves the editor, even when there is nothing to outdent.
      event.preventDefault();
    } else if (event.key === 'Enter' && !event.shiftKey) {
      edit = indent.enter(text, start, end, activeType);
    } else if (event.key === '}' || event.key === ']' || event.key === ')') {
      edit = indent.close(text, start, end, event.key);
    }
    if (!edit) return;
    event.preventDefault();
    applyEdit(edit.text, edit.start, edit.end);
  });

  // Editor font size in pixels, kept in localStorage. Ctrl/Cmd with +, -
  // and 0 change it while the editor has focus; elsewhere the browser
  // zooms the page as usual.
  var FONT_KEY = 'swimflow.editor-font';
  var FONT_MIN = 9;
  var FONT_MAX = 32;
  var fontDefault = 14;
  try {
    fontDefault = Math.round(parseFloat(window.getComputedStyle(source).fontSize)) || 14;
  } catch (error) { /* no layout (the test harness): keep 14 */ }
  var fontSize = fontDefault;
  function setFontSize(size) {
    fontSize = Math.max(FONT_MIN, Math.min(FONT_MAX, Math.round(size)));
    document.documentElement.style.setProperty('--editor-font', fontSize + 'px');
    fontSmaller.disabled = fontSize <= FONT_MIN;
    fontLarger.disabled = fontSize >= FONT_MAX;
    try {
      if (fontSize === fontDefault) localStorage.removeItem(FONT_KEY);
      else localStorage.setItem(FONT_KEY, String(fontSize));
    } catch (error) { /* ignore */ }
    syncHighlightPadding();
    syncHighlightScroll();
  }
  var fontSmaller = document.getElementById('font-smaller');
  var fontLarger = document.getElementById('font-larger');
  var fontStored = null;
  try { fontStored = parseInt(localStorage.getItem(FONT_KEY), 10); } catch (error) { /* ignore */ }
  setFontSize(fontStored > 0 ? fontStored : fontDefault);
  fontSmaller.addEventListener('click', function () { setFontSize(fontSize - 1); });
  fontLarger.addEventListener('click', function () { setFontSize(fontSize + 1); });
  source.addEventListener('keydown', function (event) {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
    if (event.key === '+' || event.key === '=') setFontSize(fontSize + 1);
    else if (event.key === '-' || event.key === '_') setFontSize(fontSize - 1);
    else if (event.key === '0') setFontSize(fontDefault);
    else return;
    event.preventDefault();
  });

  reindentButton.addEventListener('click', function () {
    var text = source.value;
    var next = window.swimflowIndent.reindent(text, activeType);
    if (next === text) return;
    // Keep the cursor on the same line, at the same place in its text.
    var start = source.selectionStart;
    var row = text.slice(0, start).split('\n').length - 1;
    var oldLine = text.split('\n')[row];
    var newLines = next.split('\n');
    var column = start - (text.lastIndexOf('\n', start - 1) + 1);
    var shift = newLines[row].length - oldLine.length;
    var offset = 0;
    for (var i = 0; i < row; i++) offset += newLines[i].length + 1;
    var caret = offset + Math.max(0, Math.min(newLines[row].length, column + shift));
    applyEdit(next, caret, caret);
  });

  window.addEventListener('hashchange', function () {
    var target = pathFromHash();
    if (target) load(target.path, target.isSession);
  });
  window.addEventListener('resize', syncHighlightPadding);

  // --- start-up ----------------------------------------------------------

  setType(activeType, true);
  setPath(null);
  renderSession();

  var initial = pathFromHash();
  if (initial) {
    load(initial.path, initial.isSession);
  } else {
    // Open the first file of the first type that has one.
    var opened = false;
    for (var t = 0; t < config.types.length && !opened; t++) {
      var name = config.types[t].name;
      if (name !== activeType) setType(name, true);
      var panel = treePanel(name);
      var first = panel ? panel.querySelector('a[data-path]') : null;
      if (first) {
        load(first.getAttribute('data-path'), false);
        opened = true;
      }
    }
    if (!opened) {
      setType(activeType, true);
      var buffers = sessionPaths();
      if (buffers.length) load(buffers[0], true);
    }
  }
})();
</script>
</script>
</body>
</html>
"##;

/// Render the entries of the type picker in the bar.
///
/// One entry per diagram type, in a list that a button opens; the first one
/// is selected by default. The client switches the file tree, the syntax highlighting and the export
/// formats when a tab is chosen.
pub fn render_tabs(types: &[TypeInfo]) -> String {
    let mut out = String::new();
    for (index, info) in types.iter().enumerate() {
        let selected = if index == 0 { "true" } else { "false" };
        out.push_str(&format!(
            "<button type=\"button\" class=\"type-tab\" role=\"option\" \
             id=\"type-tab-{name}\" aria-controls=\"tree-{name}\" data-type=\"{name}\" \
             aria-selected=\"{selected}\" title=\"{title}\">{label}</button>",
            name = html_escape(info.name),
            selected = selected,
            title = html_escape(info.description),
            label = html_escape(&capitalize(info.name)),
        ));
    }
    out
}

/// Capitalize the first letter of a type name, for the tab label.
fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Escape text for inclusion in HTML text and attribute values.
fn html_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::Registry;

    #[test]
    fn the_tabs_list_every_type() {
        let types = Registry::builtin().types();
        let html = render_tabs(&types);
        assert!(html.contains("data-type=\"activity\""), "{html}");
        assert!(html.contains("data-type=\"sequence\""), "{html}");
        assert!(html.contains("data-type=\"tree\""), "{html}");
        assert!(html.contains("data-type=\"treemap\""), "{html}");
        assert!(html.contains("data-type=\"venn\""), "{html}");
        assert!(html.contains("data-type=\"euler\""), "{html}");
        assert!(html.contains("data-type=\"sankey\""), "{html}");
        assert!(html.contains("data-type=\"sunburst\""), "{html}");
        assert!(html.contains("data-type=\"pie\""), "{html}");
        assert!(html.contains("data-type=\"manifest\""), "{html}");
        assert!(html.contains("aria-selected=\"true\""), "{html}");
        assert!(html.contains("aria-controls=\"tree-activity\""), "{html}");
        assert!(html.contains(">Activity</button>"), "{html}");
        assert!(html.contains(">Sequence</button>"), "{html}");
        assert!(html.contains(">Tree</button>"), "{html}");
        assert!(html.contains(">Treemap</button>"), "{html}");
        assert!(html.contains(">Venn</button>"), "{html}");
        assert!(html.contains(">Euler</button>"), "{html}");
        assert!(html.contains(">Sankey</button>"), "{html}");
        assert!(html.contains(">Sunburst</button>"), "{html}");
        assert!(html.contains(">Pie</button>"), "{html}");
        assert!(html.contains(">Manifest</button>"), "{html}");
        assert!(html.contains("data-type=\"gantt\""), "{html}");
        assert!(html.contains(">Gantt</button>"), "{html}");
        assert!(html.contains("data-type=\"timing\""), "{html}");
        assert!(html.contains(">Timing</button>"), "{html}");
        assert!(html.contains("data-type=\"state\""), "{html}");
        assert!(html.contains(">State</button>"), "{html}");
        // The tab bar is for navigation; the file extensions only add noise.
        assert!(!html.contains("type-ext"), "{html}");
        assert!(!html.contains(".diag"), "{html}");
        assert!(!html.contains(".seq"), "{html}");
        assert!(!html.contains(".tmap"), "{html}");
        assert!(!html.contains(".venn"), "{html}");
        assert!(!html.contains(".elr"), "{html}");
        assert!(!html.contains(".skey"), "{html}");
        assert!(!html.contains(".sbrst"), "{html}");
        assert!(!html.contains(".mfst"), "{html}");
    }
}
