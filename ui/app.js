// Desktop window logic.
//
// Left pane: the user edits enhanced Markdown text (tabs, files, search).
// Right pane: an <iframe> shows the HTML made by the Rust core.
// The Rust side is reached through Tauri commands (window.__TAURI__.core.invoke).
// If this page is opened in a normal browser, file opening and a hint text
// still work, but rendering needs the real Tauri window.

const $ = (id) => document.getElementById(id);
const sourceInput = $("sourceInput");
const editorWrap = $("editorWrap");
const editorScroll = $("editorScroll");
const highlightEl = $("highlight");
const highlightCode = $("highlightCode");
const lineNumbersInner = $("lineNumbersInner");
const previewFrame = $("previewFrame");
const diagnosticsList = $("diagnosticsList");
const diagnosticsCount = $("diagnosticsCount");
const statusText = $("statusText");
const jsToggle = $("jsToggle");
const openButton = $("openButton");
const openInput = $("openInput");
const folderInput = $("folderInput");
const saveButton = $("saveButton");
const saveAsButton = $("saveAsButton");
const newButton = $("newButton");
const sidebarToggle = $("sidebarToggle");
const workspace = $("workspace");
const layout = $("layout");
const tabsEl = $("tabs");
const completionBox = $("completionBox");

const tauriInvoke =
  window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__.core.invoke : null;

const SAMPLE = `# Привет!

Обычный Markdown работает как раньше: **жирный** текст и списки.

- один
- два

<callout type="warning" title="Внимание">
Это новый элемент. Внутри можно писать обычный Markdown:
<badge color="green">NEW</badge> и клавиша <kbd>Ctrl+S</kbd>.
</callout>

<spoiler title="Нажми, чтобы открыть">Скрытый текст.</spoiler>

<tabs>
<tab title="Первый">Содержимое первого таба.</tab>
<tab title="Второй">Содержимое второго таба.</tab>
</tabs>

$$
E = mc^2
$$
`;

// ------------------------------------------------------------------ settings
const DEFAULT_SETTINGS = {
  theme: "light",
  fontSize: 14,
  wrap: true,
  autosaveMs: 15000,
  js: false,
  sidebarHidden: true,
  editorPercent: 50,
  zoom: 100,
};
let settings = { ...DEFAULT_SETTINGS };
try {
  const raw = localStorage.getItem("emd:settings:v2");
  if (raw) settings = { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
} catch (e) { /* settings are optional */ }

function saveSettings() {
  try { localStorage.setItem("emd:settings:v2", JSON.stringify(settings)); } catch (e) {}
}

function applyThemeChrome() {
  const theme = settings.theme || "light";
  document.body.dataset.emdTheme = theme;
  document.documentElement.style.colorScheme =
    theme === "dark" || theme === "contrast" ? "dark" : "light";
}

function applySettings() {
  applyThemeChrome();
  $("themeSelect").value = settings.theme || "light";
  $("fontSizeRange").value = settings.fontSize;
  $("fontSizeLabel").textContent = settings.fontSize;
  editorWrap.style.setProperty("--editor-font", settings.fontSize + "px");
  $("wrapToggle").checked = !!settings.wrap;
  editorScroll.classList.toggle("no-wrap", !settings.wrap);
  sourceInput.setAttribute("wrap", settings.wrap ? "soft" : "off");
  $("autosaveSelect").value = String(settings.autosaveMs || 0);
  jsToggle.checked = !!settings.js;
  workspace.classList.toggle("sidebar-hidden", !!settings.sidebarHidden);
  layout.style.setProperty("--editor-percent", settings.editorPercent + "%");
  applyZoom();
}

function applyZoom() {
  previewFrame.style.zoom = (settings.zoom || 100) / 100;
  $("zoomLabel").textContent = (settings.zoom || 100) + "%";
}

// ------------------------------------------------------------------ documents
let documents = [];
let activeDocId = null;
let docSeq = 0;
let projectDir = null;
let projectFiles = [];
let browserProjectFiles = new Map();
let tagCatalog = [];
let renderSeq = 0;

function activeDoc() {
  return documents.find((d) => d.id === activeDocId) || null;
}

function baseName(p) {
  const parts = String(p).split(/[\\/]/);
  return parts[parts.length - 1] || String(p);
}
function dirName(p) {
  const s = String(p);
  const idx = Math.max(s.lastIndexOf("/"), s.lastIndexOf("\\"));
  return idx >= 0 ? s.slice(0, idx) : "";
}
function stripExtension(name) {
  return name.replace(/\.[^.]*$/, "") || "document";
}
function suggestedFileName(doc) {
  const fm = parseFrontmatter(doc.text);
  let title = fm.attrs.title || stripExtension(doc.title || "document");
  title = title.replace(/[\\/:*?"<>|]/g, "-").trim();
  return (title || "document") + ".md";
}

function setStatus(text) {
  statusText.textContent = text;
}

function createDocument({ title, path = null, text, savedText }) {
  const doc = {
    id: ++docSeq,
    title: title || "Новый документ",
    path,
    text,
    savedText: savedText !== undefined ? savedText : text,
    cursor: 0,
    scrollTop: 0,
    scrollLeft: 0,
    fileStamp: null,
  };
  documents.push(doc);
  return doc;
}

function syncActiveFromEditor() {
  const doc = activeDoc();
  if (!doc) return;
  doc.text = sourceInput.value;
  doc.cursor = sourceInput.selectionStart || 0;
  doc.scrollTop = sourceInput.scrollTop;
  doc.scrollLeft = sourceInput.scrollLeft;
}

function switchDocument(id) {
  if (!documents.some((d) => d.id === id)) return;
  syncActiveFromEditor();
  activeDocId = id;
  const doc = activeDoc();
  sourceInput.value = doc.text;
  sourceInput.selectionStart = doc.cursor || 0;
  sourceInput.selectionEnd = doc.cursor || 0;
  sourceInput.scrollTop = doc.scrollTop || 0;
  sourceInput.scrollLeft = doc.scrollLeft || 0;
  $("externalBanner").hidden = true;
  updateTabBar();
  updateHighlight();
  updateLineNumbers();
  fillFrontmatter(true);
  loadCatalog(doc.path ? dirName(doc.path) : projectDir);
  renderNow();
}

function updateTabBar() {
  tabsEl.replaceChildren();
  for (const doc of documents) {
    const dirty = doc.text !== doc.savedText;
    const tab = document.createElement("div");
    tab.className = "doc-tab";
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", doc.id === activeDocId ? "true" : "false");
    tab.tabIndex = 0;
    tab.title = doc.path || doc.title;
    const titleSpan = document.createElement("span");
    titleSpan.className = "doc-tab__title";
    titleSpan.textContent = doc.title;
    tab.appendChild(titleSpan);
    if (dirty) {
      const dot = document.createElement("span");
      dot.className = "doc-tab__dirty";
      dot.textContent = "●";
      dot.title = "Не сохранено";
      tab.appendChild(dot);
    }
    const close = document.createElement("button");
    close.type = "button";
    close.className = "doc-tab__close";
    close.textContent = "×";
    close.setAttribute("aria-label", "Закрыть " + doc.title);
    close.addEventListener("click", (e) => {
      e.stopPropagation();
      closeDocument(doc.id);
    });
    tab.appendChild(close);
    tab.addEventListener("click", () => switchDocument(doc.id));
    tab.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") { e.preventDefault(); switchDocument(doc.id); }
    });
    tab.addEventListener("auxclick", (e) => {
      if (e.button === 1) closeDocument(doc.id);
    });
    tabsEl.appendChild(tab);
  }
}

function closeDocument(id) {
  const idx = documents.findIndex((d) => d.id === id);
  if (idx < 0) return;
  const doc = documents[idx];
  if (doc.text !== doc.savedText) {
    if (!confirm(`Закрыть «${doc.title}» без сохранения?`)) return;
  }
  documents.splice(idx, 1);
  if (documents.length === 0) {
    const fresh = createDocument({ title: "Новый документ", text: "# Новый документ\n\n", savedText: "# Новый документ\n\n" });
    activeDocId = fresh.id;
    sourceInput.value = fresh.text;
    updateTabBar();
    updateHighlight();
    updateLineNumbers();
    renderNow();
    return;
  }
  if (activeDocId === id) {
    activeDocId = documents[Math.min(idx, documents.length - 1)].id;
    const next = activeDoc();
    sourceInput.value = next.text;
    updateTabBar();
    updateHighlight();
    updateLineNumbers();
    fillFrontmatter(true);
    renderNow();
  } else {
    updateTabBar();
  }
}

async function openFilePath(path, gotoLine = null) {
  const existing = documents.find((d) => d.path === path);
  if (existing) {
    switchDocument(existing.id);
    if (gotoLine) gotoLineCol(gotoLine, 1);
    return;
  }
  if (!tauriInvoke) return;
  try {
    const text = await tauriInvoke("read_text_file", { path });
    let stamp = null;
    try { stamp = await tauriInvoke("file_info", { path }); } catch (e) {}
    const doc = createDocument({ title: baseName(path), path, text, savedText: text });
    doc.fileStamp = stamp;
    addRecent(path);
    switchDocument(doc.id);
    if (gotoLine) gotoLineCol(gotoLine, 1);
    setStatus("Открыт файл: " + baseName(path));
  } catch (err) {
    setStatus("Не удалось открыть файл: " + String(err));
  }
}

async function openFileObject(file) {
  const text = await file.text();
  const doc = createDocument({ title: file.name, text, savedText: text });
  switchDocument(doc.id);
  setStatus("Открыт файл: " + file.name);
}

// ------------------------------------------------------------------ recents
function loadRecents() {
  try { return JSON.parse(localStorage.getItem("emd:recent:v1") || "[]"); } catch (e) { return []; }
}
function addRecent(path) {
  if (!path) return;
  const list = [path, ...loadRecents().filter((p) => p !== path)].slice(0, 10);
  try { localStorage.setItem("emd:recent:v1", JSON.stringify(list)); } catch (e) {}
  renderRecents();
}
function renderRecents() {
  const list = $("recentList");
  list.replaceChildren();
  const items = loadRecents();
  if (!items.length) {
    const li = document.createElement("li");
    li.textContent = "Пока пусто.";
    list.appendChild(li);
    return;
  }
  for (const p of items) {
    const li = document.createElement("li");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = baseName(p);
    btn.title = p;
    btn.addEventListener("click", () => openFilePath(p));
    li.appendChild(btn);
    list.appendChild(li);
  }
}
$("clearRecentButton").addEventListener("click", () => {
  try { localStorage.removeItem("emd:recent:v1"); } catch (e) {}
  renderRecents();
});

// ------------------------------------------------------------------ catalog / completion
const FALLBACK_TAGS = [
  "callout", "note", "spoiler", "badge", "kbd", "tabs", "tab", "accordion", "panel",
  "columns", "col", "cards", "card", "youtube", "vimeo", "video", "audio", "mermaid",
  "math", "codeblock", "figure", "image", "abbr", "ruby", "date", "user", "tooltip",
  "blur", "copy", "shortcut", "color", "unit", "rating", "progress", "counter", "timer",
  "hero", "section", "toc", "grid", "cell", "steps", "step", "timeline", "event",
  "gallery", "before-after", "qrcode", "chart", "csv-table", "map", "embed", "file",
  "playlist", "video-chapters", "quiz", "flashcard", "fill-blank", "checklist", "poll",
  "dialog", "api", "diff", "json", "file-tree", "commit", "terminal", "recipe",
  "pricing", "pros-cons", "breadcrumb", "reading-progress", "backtotop", "include", "if", "var",
].map((tag) => ({ tag, content_mode: "markdown", attributes: [] }));

let catalogByTag = new Map();
async function loadCatalog(baseDir) {
  if (tauriInvoke) {
    try {
      const data = await tauriInvoke("tag_catalog", { baseDir: baseDir || null });
      if (Array.isArray(data) && data.length) {
        tagCatalog = data;
        catalogByTag = new Map(tagCatalog.map((c) => [c.tag, c]));
        return;
      }
    } catch (e) { /* fall through to fallback */ }
  }
  tagCatalog = FALLBACK_TAGS;
  catalogByTag = new Map(tagCatalog.map((c) => [c.tag, c]));
}

let completionItems = [];
let completionIndex = 0;
let completionRange = null;
let suppressCompletion = false;

function escapeHtml(s) {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function highlightTag(tagText, isError) {
  const m = tagText.match(/^(<\/?)([A-Za-z][A-Za-z0-9_-]*)([\s\S]*?)(\/?>)$/);
  if (!m) return escapeHtml(tagText);
  let attrs = m[3];
  let attrHtml = "";
  const attrRe = /([A-Za-z_:][A-Za-z0-9_:.-]*)(\s*=\s*)("[^"]*"|'[^']*'|[^\s>]+)?/g;
  let last = 0, am;
  while ((am = attrRe.exec(attrs)) !== null) {
    attrHtml += escapeHtml(attrs.slice(last, am.index));
    attrHtml += `<span class="tok-attr">${escapeHtml(am[1])}</span>${escapeHtml(am[2] || "")}`;
    if (am[3] !== undefined) attrHtml += `<span class="tok-val">${escapeHtml(am[3])}</span>`;
    last = am.index + am[0].length;
  }
  attrHtml += escapeHtml(attrs.slice(last));
  const body = `<span class="tok-punct">${escapeHtml(m[1])}</span><span class="tok-tag">${escapeHtml(m[2])}</span>${attrHtml}<span class="tok-punct">${escapeHtml(m[4])}</span>`;
  return isError ? `<span class="tok-error">${body}</span>` : body;
}

function highlightTagsSegment(seg) {
  const tagRe = /<\/?[A-Za-z][A-Za-z0-9_-]*(?:\s+[A-Za-z_:][A-Za-z0-9_:.-]*(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*\s*\/?>/g;
  const matches = [...seg.matchAll(tagRe)];
  const VOID_TAGS = new Set(["br", "img", "input", "hr", "meta", "link", "source", "wbr"]);
  const stack = [];
  const errorIdx = new Set();
  matches.forEach((m, idx) => {
    const full = m[0];
    const closing = full.startsWith("</");
    const nameMatch = full.match(/^<\/?([A-Za-z][A-Za-z0-9_-]*)/);
    const name = nameMatch ? nameMatch[1].toLowerCase() : "";
    const selfClosing = /\/\s*>$/.test(full);
    const mode = (catalogByTag.get(name) || {}).content_mode || "";
    if (closing) {
      let found = -1;
      for (let i = stack.length - 1; i >= 0; i--) {
        if (stack[i].name === name) { found = i; break; }
      }
      if (found >= 0) stack.splice(found, 1);
      else errorIdx.add(idx);
    } else if (!selfClosing && !VOID_TAGS.has(name) && mode !== "leaf") {
      stack.push({ name, idx });
    }
  });
  stack.forEach((s) => errorIdx.add(s.idx));

  let out = "", last = 0;
  matches.forEach((m, idx) => {
    out += escapeHtml(seg.slice(last, m.index));
    out += highlightTag(m[0], errorIdx.has(idx));
    last = m.index + m[0].length;
  });
  out += escapeHtml(seg.slice(last));
  return out;
}

function highlightSource(text) {
  const fenceRe = /```[\s\S]*?```/g;
  let out = "", last = 0, m;
  while ((m = fenceRe.exec(text)) !== null) {
    out += highlightTagsSegment(text.slice(last, m.index));
    out += `<span class="tok-code">${escapeHtml(m[0])}</span>`;
    last = m.index + m[0].length;
  }
  out += highlightTagsSegment(text.slice(last));
  return out;
}

let lastLineCount = -1;
function updateLineNumbers() {
  const count = sourceInput.value.split("\n").length;
  if (count === lastLineCount) return;
  lastLineCount = count;
  let s = "";
  for (let i = 1; i <= count; i++) s += i + "\n";
  lineNumbersInner.textContent = s;
}

function updateHighlight() {
  highlightCode.innerHTML = highlightSource(sourceInput.value) + "\n";
  syncEditorScroll();
  updateStatusBar();
}

function syncEditorScroll() {
  highlightEl.scrollTop = sourceInput.scrollTop;
  highlightEl.scrollLeft = sourceInput.scrollLeft;
  lineNumbersInner.style.transform = `translateY(${-sourceInput.scrollTop}px)`;
}
sourceInput.addEventListener("scroll", syncEditorScroll);

function closeCompletion() {
  completionBox.hidden = true;
  completionItems = [];
}

function showCompletion(items, rangeStart, rangeEnd) {
  completionItems = items.slice(0, 12);
  completionRange = { start: rangeStart, end: rangeEnd };
  completionIndex = 0;
  if (!completionItems.length) { closeCompletion(); return; }
  renderCompletion();
  const wrapRect = editorWrap.getBoundingClientRect();
  const text = sourceInput.value;
  const cursor = sourceInput.selectionStart || 0;
  const before = text.slice(0, cursor);
  const lineIndex = before.split("\n").length - 1;
  const lineStart = before.lastIndexOf("\n") + 1;
  const col = before.slice(lineStart).length;
  const lineHeight = (settings.fontSize || 14) * 1.55;
  const charWidth = (settings.fontSize || 14) * 0.6;
  let top = (lineIndex + 1) * lineHeight - sourceInput.scrollTop + 6;
  let left = 52 + Math.min(col * charWidth, 420) - sourceInput.scrollLeft;
  top = Math.max(6, Math.min(top, wrapRect.height - 170));
  left = Math.max(6, Math.min(left, Math.max(6, wrapRect.width - 320)));
  completionBox.style.top = top + "px";
  completionBox.style.left = left + "px";
  completionBox.hidden = false;
}

function renderCompletion() {
  completionBox.replaceChildren();
  completionItems.forEach((item, i) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "completion-item" + (i === completionIndex ? " is-active" : "");
    btn.setAttribute("role", "option");
    const label = document.createElement("span");
    label.textContent = item.label;
    btn.appendChild(label);
    if (item.detail) {
      const hint = document.createElement("span");
      hint.className = "hint";
      hint.textContent = item.detail;
      btn.appendChild(hint);
    }
    btn.addEventListener("mousedown", (e) => {
      e.preventDefault();
      selectCompletion(i);
    });
    completionBox.appendChild(btn);
  });
}

function selectCompletion(index) {
  const item = completionItems[index];
  if (!item || !completionRange) return;
  const start = completionRange.start;
  const end = completionRange.end;
  suppressCompletion = true;
  sourceInput.setRangeText(item.insertText, start, end, "end");
  const cursor = start + item.insertText.length + (item.cursorBack || 0);
  sourceInput.selectionStart = cursor;
  sourceInput.selectionEnd = cursor;
  closeCompletion();
  sourceInput.focus();
  onEditorInput();
}

function currentTagItems(after, lineStart, cursor) {
  const items = [];
  const prefix = after.replace(/^\//, "");
  for (const entry of tagCatalog) {
    if (!entry.tag.startsWith(prefix)) continue;
    const mode = entry.content_mode || "markdown";
    const insertText = mode === "leaf" ? `<${entry.tag} ` : `<${entry.tag}>`;
    items.push({
      label: entry.tag,
      detail: mode,
      insertText,
      cursorBack: 0,
    });
  }
  return { items, rangeStart: lineStart + 1 };
}

function maybeShowCompletion() {
  if (suppressCompletion) { suppressCompletion = false; return; }
  const text = sourceInput.value;
  const cursor = sourceInput.selectionStart || 0;
  const lineStart = text.lastIndexOf("\n", cursor - 1) + 1;
  const linePrefix = text.slice(lineStart, cursor);
  const lt = linePrefix.lastIndexOf("<");
  if (lt < 0 || linePrefix.slice(lt).includes(">")) { closeCompletion(); return; }
  const after = linePrefix.slice(lt + 1);

  if (after.startsWith("/")) {
    const namePrefix = after.slice(1);
    if (!/^[A-Za-z0-9-]*$/.test(namePrefix)) { closeCompletion(); return; }
    const items = tagCatalog
      .filter((c) => c.tag.starts_with(namePrefix))
      .map((c) => ({ label: c.tag, detail: "закрывающий", insertText: c.tag, cursorBack: 0 }));
    showCompletion(items, lineStart + lt + 2, cursor);
    return;
  }

  if (/\s/.test(after)) {
    const tagName = (after.match(/^[A-Za-z][A-Za-z0-9_-]*/)?.[0] || "").toLowerCase();
    const entry = catalogByTag.get(tagName);
    if (!entry) { closeCompletion(); return; }
    const eqPos = after.indexOf("=");
    if (eqPos >= 0) {
      // Enum value completion inside quotes.
      const attrName = after.slice(after.lastIndexOf(" ", eqPos) + 1, eqPos).trim().split(/\s+/).pop();
      const attr = (entry.attributes || []).find((a) => a.name === attrName);
      if (attr && Array.isArray(attr.values)) {
        let valuePrefix = after.slice(eqPos + 1).replace(/^["']/, "");
        const items = attr.values
          .filter((v) => v.startsWith(valuePrefix))
          .map((v) => ({ label: v, detail: attrName, insertText: v, cursorBack: 0 }));
        const valueStart = cursor - valuePrefix.length;
        showCompletion(items, valueStart, cursor);
        return;
      }
      closeCompletion();
      return;
    }
    const partial = after.split(/\s+/).pop() || "";
    const used = new Set(
      after.split(/\s+/).slice(1).map((w) => w.split("=")[0].toLowerCase())
    );
    const items = (entry.attributes || [])
      .filter((a) => !used.has(a.name) && a.name.startsWith(partial))
      .map((a) => ({
        label: a.name,
        detail: a.type + (a.required ? " · обязательное" : ""),
        insertText: `${a.name}=""`,
        cursorBack: -1,
      }));
    showCompletion(items, cursor - partial.length, cursor);
    return;
  }

  if (/^[A-Za-z0-9-]*$/.test(after)) {
    const { items } = currentTagItems(after, lineStart, cursor);
    showCompletion(items, lineStart + lt + 1, cursor);
    return;
  }
  closeCompletion();
}

function insertAtCursor(insertText, cursorBack = 0) {
  const start = sourceInput.selectionStart || 0;
  const end = sourceInput.selectionEnd || 0;
  sourceInput.setRangeText(insertText, start, end, "end");
  const cursor = start + insertText.length + cursorBack;
  sourceInput.selectionStart = cursor;
  sourceInput.selectionEnd = cursor;
  onEditorInput();
}

const VOID_TAGS = new Set(["br", "img", "input", "hr", "meta", "link", "source", "wbr"]);
function tryAutoCloseTag() {
  const text = sourceInput.value;
  const cursor = sourceInput.selectionStart || 0;
  const before = text.slice(0, cursor);
  if (before.endsWith("/")) return false;
  const lt = before.lastIndexOf("<");
  if (lt < 0) return false;
  const between = before.slice(lt + 1);
  if (between.includes(">")) return false;
  const m = between.match(/^\s*([A-Za-z][A-Za-z0-9_-]*)/);
  if (!m) return false;
  const name = m[1].toLowerCase();
  if (VOID_TAGS.has(name)) return false;
  const entry = catalogByTag.get(name);
  if (entry && entry.content_mode === "leaf") return false;
  const after = text.slice(cursor);
  if (after.startsWith(`</${name}>`)) return false;
  // Quotes must be balanced inside the tag so far.
  const quotes = (between.match(/"/g) || []).length;
  if (quotes % 2 !== 0) return false;
  insertAtCursor(`></${name}>`, -(name.length + 3));
  return true;
}

sourceInput.addEventListener("keydown", (e) => {
  if (e.key === "Escape") { closeCompletion(); return; }
  if (!completionBox.hidden && completionItems.length) {
    if (e.key === "ArrowDown") { e.preventDefault(); completionIndex = (completionIndex + 1) % completionItems.length; renderCompletion(); return; }
    if (e.key === "ArrowUp") { e.preventDefault(); completionIndex = (completionIndex - 1 + completionItems.length) % completionItems.length; renderCompletion(); return; }
    if (e.key === "Enter" || e.key === "Tab") { e.preventDefault(); selectCompletion(completionIndex); return; }
  }
  if (e.key === ">" && !e.ctrlKey && !e.metaKey && !e.altKey) {
    if (tryAutoCloseTag()) { e.preventDefault(); return; }
  }
  if (e.key === "Enter") {
    const text = sourceInput.value;
    const cursor = sourceInput.selectionStart || 0;
    const before = text.slice(0, cursor);
    const after = text.slice(cursor);
    const m = before.match(/<([A-Za-z][A-Za-z0-9_-]*)[^<>]*>$/);
    if (m && after.startsWith(`</${m[1]}>`)) {
      e.preventDefault();
      const indentMatch = before.split("\n").pop().match(/^\s*/);
      const indent = indentMatch ? indentMatch[0] : "";
      insertAtCursor(`\n${indent}  \n${indent}`, -(m[1].length + 3));
      return;
    }
  }
  if (e.key === "Tab") {
    e.preventDefault();
    insertAtCursor("  ");
  }
});

// ------------------------------------------------------------------ frontmatter
function parseFrontmatter(text) {
  const attrs = [];
  const map = {};
  if (!text.startsWith("---\n") && !text.startsWith("---\r\n")) {
    return { attrs, map, bodyStart: 0, has: false };
  }
  const lines = text.split("\n");
  let offset = lines[0].length + 1;
  for (let i = 1; i < lines.length; i++) {
    const line = lines[i].replace(/\r$/, "");
    if (line.trim() === "---" || line.trim() === "...") {
      return { attrs, map, bodyStart: offset + lines[i].length + 1, has: true };
    }
    const colon = line.indexOf(":");
    if (colon > 0) {
      const key = line.slice(0, colon).trim();
      let value = line.slice(colon + 1).trim();
      if (value.length >= 2 && ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'")))) {
        value = value.slice(1, -1);
      }
      if (key) { attrs.push([key, value]); map[key] = value; }
    }
    offset += lines[i].length + 1;
  }
  return { attrs, map, bodyStart: 0, has: false };
}

function fillFrontmatter(force = false) {
  const active = document.activeElement;
  if (!force && ["fmTitle", "fmAuthor", "fmTags", "fmVars"].includes(active && active.id)) return;
  const fm = parseFrontmatter(sourceInput.value);
  $("fmTitle").value = fm.map.title || "";
  $("fmAuthor").value = fm.map.author || "";
  $("fmTags").value = fm.map.tags || "";
  $("fmDraft").checked = (fm.map.draft || "").toLowerCase() === "true";
  const known = new Set(["title", "author", "tags", "draft"]);
  $("fmVars").value = fm.attrs
    .filter(([k]) => !known.has(k))
    .map(([k, v]) => `${k}=${v}`)
    .join("\n");
}

$("fmApplyButton").addEventListener("click", () => {
  const doc = activeDoc();
  if (!doc) return;
  const current = parseFrontmatter(sourceInput.value);
  const body = sourceInput.value.slice(current.bodyStart).replace(/^\n+/, "");
  const pairs = [];
  const put = (k, v) => { if (v !== "" && v !== null && v !== undefined) pairs.push([k, String(v)]); };
  put("title", $("fmTitle").value.trim());
  put("author", $("fmAuthor").value.trim());
  put("tags", $("fmTags").value.trim());
  if ($("fmDraft").checked) pairs.push(["draft", "true"]);
  const customKeys = new Set();
  for (const line of $("fmVars").value.split("\n")) {
    const eq = line.indexOf("=");
    if (eq > 0) {
      const k = line.slice(0, eq).trim();
      const v = line.slice(eq + 1).trim();
      if (k) { customKeys.add(k); pairs.push([k, v]); }
    }
  }
  const known = new Set(["title", "author", "tags", "draft", ...customKeys]);
  for (const [k, v] of current.attrs) {
    if (!known.has(k)) pairs.push([k, v]);
  }
  const head = pairs.length
    ? "---\n" + pairs.map(([k, v]) => `${k}: ${v}`).join("\n") + "\n---\n\n"
    : "";
  sourceInput.value = head + body;
  sourceInput.selectionStart = sourceInput.selectionEnd = sourceInput.value.length;
  onEditorInput();
  setStatus("Служебная шапка обновлена");
});

$("fmRemoveButton").addEventListener("click", () => {
  const fm = parseFrontmatter(sourceInput.value);
  if (!fm.has) return;
  sourceInput.value = sourceInput.value.slice(fm.bodyStart).replace(/^\n+/, "");
  onEditorInput();
});

for (const id of ["fmTitle", "fmAuthor", "fmTags", "fmVars"]) {
  $(id).addEventListener("keydown", (e) => e.stopPropagation());
}

// ------------------------------------------------------------------ rendering
function pluralRu(n, forms) {
  const n10 = n % 10;
  const n100 = n % 100;
  if (n10 === 1 && n100 !== 11) return forms[0];
  if (n10 >= 2 && n10 <= 4 && (n100 < 12 || n100 > 14)) return forms[1];
  return forms[2];
}

function updateStatusBar() {
  const text = sourceInput.value;
  const pos = sourceInput.selectionStart || 0;
  const before = text.slice(0, pos);
  const line = before.split("\n").length;
  const col = before.length - before.lastIndexOf("\n");
  const cursorEl = $("cursorPos");
  if (cursorEl) cursorEl.textContent = `Строка ${line}, столбец ${col}`;
  const words = text.trim() ? text.trim().split(/\s+/).length : 0;
  const wordsEl = $("wordCount");
  if (wordsEl) wordsEl.textContent = `${words} ${pluralRu(words, ["слово", "слова", "слов"])}`;
}

const diagToggle = $("diagToggle");
if (diagToggle) {
  diagToggle.addEventListener("click", () => {
    const panel = $("diagnosticsPanel");
    panel.hidden = !panel.hidden;
  });
}

function showDiagnostics(diagnostics) {
  diagnosticsList.replaceChildren();
  const errors = (diagnostics || []).filter((d) => d.level === "error").length;
  const warnings = (diagnostics || []).filter((d) => d.level !== "error").length;
  diagnosticsCount.textContent =
    diagnostics && diagnostics.length ? `(${errors} ошибок, ${warnings} предупреждений)` : "";
  const toggle = $("diagToggle");
  if (toggle) {
    if (!diagnostics || !diagnostics.length) {
      toggle.textContent = "✓ Без ошибок";
    } else if (errors > 0) {
      toggle.textContent = `✕ ${errors} ${pluralRu(errors, ["ошибка", "ошибки", "ошибок"])}${warnings ? ` · ${warnings} ${pluralRu(warnings, ["предупреждение", "предупреждения", "предупреждений"])}` : ""}`;
    } else {
      toggle.textContent = `⚠ ${warnings} ${pluralRu(warnings, ["предупреждение", "предупреждения", "предупреждений"])}`;
    }
  }
  if (!diagnostics || !diagnostics.length) {
    const li = document.createElement("li");
    li.className = "ok";
    li.textContent = "Ошибок и предупреждений нет.";
    diagnosticsList.appendChild(li);
    return;
  }
  for (const d of diagnostics) {
    const li = document.createElement("li");
    li.className = d.level === "error" ? "error" : "warning";
    const btn = document.createElement("button");
    btn.type = "button";
    const kind = d.level === "error" ? "Ошибка" : "Предупреждение";
    btn.textContent = `${d.line}:${d.col} — ${kind}${d.code ? " " + d.code : ""}: ${d.message}`;
    btn.addEventListener("click", () => gotoLineCol(d.line, d.col));
    li.appendChild(btn);
    diagnosticsList.appendChild(li);
  }
}

function gotoLineCol(line, col) {
  const lines = sourceInput.value.split("\n");
  let index = 0;
  for (let i = 0; i < Math.min(line - 1, lines.length - 1); i++) index += lines[i].length + 1;
  index += Math.max(0, col - 1);
  sourceInput.focus();
  sourceInput.selectionStart = index;
  sourceInput.selectionEnd = index;
  const lineHeight = (settings.fontSize || 14) * 1.55;
  sourceInput.scrollTop = Math.max(0, (line - 1) * lineHeight - lineHeight * 2);
  syncEditorScroll();
  updateStatusBar();
}

let renderTimer = null;
function scheduleRender() {
  clearTimeout(renderTimer);
  renderTimer = setTimeout(renderNow, 350);
}

async function renderNow() {
  const doc = activeDoc();
  if (!doc) return;
  if (!tauriInvoke) {
    previewFrame.srcdoc =
      "<p style='font-family:sans-serif;padding:1rem'>Откройте эту страницу внутри приложения Tauri — " +
      "здесь превращение текста в HTML выполняет Rust-ядро.</p>";
    setStatus("Нужен запуск через Tauri");
    showDiagnostics([]);
    return;
  }
  const mySeq = ++renderSeq;
  setStatus("Обновляю результат…");
  try {
    const result = await tauriInvoke("render_markdown", {
      source: doc.text,
      withJs: jsToggle.checked,
      title: doc.title,
      theme: $("themeSelect").value,
      baseDir: doc.path ? dirName(doc.path) : projectDir,
    });
    if (mySeq !== renderSeq || activeDoc() !== doc) return;
    previewFrame.srcdoc = result.html;
    showDiagnostics(result.diagnostics);
    setStatus(doc.title + (doc.text !== doc.savedText ? " ●" : ""));
  } catch (err) {
    if (mySeq !== renderSeq) return;
    setStatus("Не удалось обновить результат");
    showDiagnostics([{ level: "error", line: 1, col: 1, code: "", message: String(err) }]);
  }
}

// ------------------------------------------------------------------ autosave drafts
let autosaveTimer = null;
function saveDraft(doc) {
  if (!doc) return;
  try {
    localStorage.setItem(
      "emd:draft:" + (doc.path || "doc-" + doc.id),
      JSON.stringify({ text: doc.text, savedAt: Date.now() })
    );
    const time = new Date().toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    setStatus("Черновик сохранён в " + time);
  } catch (e) { /* storage may be unavailable */ }
}
function scheduleAutosave() {
  clearTimeout(autosaveTimer);
  const ms = parseInt(settings.autosaveMs || 0, 10);
  if (!ms) return;
  autosaveTimer = setTimeout(() => saveDraft(activeDoc()), ms);
}

// ------------------------------------------------------------------ editor events
function onEditorInput(event) {
  const doc = activeDoc();
  if (!doc) return;
  doc.text = sourceInput.value;
  doc.cursor = sourceInput.selectionStart || 0;
  updateStatusBar();
  updateTabBar();
  if (!(event && event.isComposing)) {
    updateHighlight();
    updateLineNumbers();
    maybeShowCompletion();
  }
  scheduleRender();
  scheduleAutosave();
}
sourceInput.addEventListener("input", onEditorInput);
document.addEventListener("selectionchange", () => {
  if (document.activeElement === sourceInput) updateStatusBar();
});
sourceInput.addEventListener("click", () => closeCompletion());
sourceInput.addEventListener("blur", () => setTimeout(closeCompletion, 120));

// ------------------------------------------------------------------ files: open/save
function downloadBytes(bytes, filename, mime) {
  const blob = new Blob([bytes], { type: mime || "application/octet-stream" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
function downloadText(text, filename, mime) {
  downloadBytes([new TextEncoder().encode(text)], filename, mime || "text/plain;charset=utf-8");
}
function base64ToBytes(b64) {
  const binary = atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}
function bytesToBase64(bytes) {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

async function saveDocument(asNew) {
  const doc = activeDoc();
  if (!doc) return false;
  syncActiveFromEditor();
  if (!tauriInvoke) {
    downloadText(doc.text, suggestedFileName(doc), "text/markdown;charset=utf-8");
    doc.savedText = doc.text;
    updateTabBar();
    return true;
  }
  try {
    let path = doc.path;
    const previousPath = doc.path;
    if (asNew || !path) {
      path = await tauriInvoke("pick_save_file", { defaultName: suggestedFileName(doc) });
      if (!path) return false;
      doc.path = path;
      doc.title = baseName(path);
    }
    if (previousPath && previousPath === doc.path && doc.savedText !== doc.text) {
      try { await tauriInvoke("save_snapshot", { path: doc.path, content: doc.savedText }); } catch (e) {}
    }
    await tauriInvoke("write_text_file", { path: doc.path, content: doc.text });
    doc.savedText = doc.text;
    try { doc.fileStamp = await tauriInvoke("file_info", { path: doc.path }); } catch (e) {}
    try { localStorage.removeItem("emd:draft:" + doc.path); } catch (e) {}
    addRecent(doc.path);
    updateTabBar();
    fillFrontmatter(true);
    loadCatalog(dirName(doc.path));
    renderNow();
    setStatus("Сохранено: " + baseName(doc.path));
    return true;
  } catch (err) {
    setStatus("Не удалось сохранить: " + String(err));
    return false;
  }
}

saveButton.addEventListener("click", () => saveDocument(false));
saveAsButton.addEventListener("click", () => saveDocument(true));
newButton.addEventListener("click", () => {
  const doc = createDocument({ title: "Новый документ", text: "# Новый документ\n\n", savedText: "" });
  switchDocument(doc.id);
  sourceInput.focus();
});

openButton.addEventListener("click", async () => {
  if (tauriInvoke) {
    try {
      const path = await tauriInvoke("pick_open_file");
      if (path) await openFilePath(path);
      return;
    } catch (e) { /* fall through to browser picker */ }
  }
  openInput.click();
});
openInput.addEventListener("change", async () => {
  const file = openInput.files && openInput.files[0];
  if (file) await openFileObject(file);
  openInput.value = "";
});

// ------------------------------------------------------------------ project sidebar
async function setProjectDir(dir) {
  projectDir = dir;
  browserProjectFiles = new Map();
  $("folderPath").textContent = dir;
  if (tauriInvoke) {
    try {
      projectFiles = await tauriInvoke("list_project_files", { dir });
    } catch (e) {
      projectFiles = [];
      setStatus("Не удалось прочитать папку: " + String(e));
    }
  }
  renderFileList();
  loadCatalog(dir);
}

function renderFileList() {
  const list = $("fileList");
  list.replaceChildren();
  const filter = ($("fileFilter").value || "").toLowerCase();
  const addItem = (label, title, onClick) => {
    const li = document.createElement("li");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = label;
    btn.title = title;
    btn.addEventListener("click", onClick);
    li.appendChild(btn);
    list.appendChild(li);
  };
  if (browserProjectFiles.size) {
    for (const [rel, file] of [...browserProjectFiles.entries()].sort()) {
      if (!filter || rel.toLowerCase().includes(filter)) {
        addItem(rel, rel, () => openFileObject(file));
      }
    }
    return;
  }
  if (!projectFiles.length) {
    const li = document.createElement("li");
    li.textContent = "Файлов нет или папка не выбрана.";
    list.appendChild(li);
    return;
  }
  for (const f of projectFiles) {
    if (!filter || f.relative.toLowerCase().includes(filter)) {
      addItem(f.relative, f.path, () => openFilePath(f.path));
    }
  }
}
$("fileFilter").addEventListener("input", renderFileList);

$("chooseFolderButton").addEventListener("click", async () => {
  if (tauriInvoke) {
    try {
      const dir = await tauriInvoke("pick_folder");
      if (dir) await setProjectDir(dir);
      return;
    } catch (e) { /* fall through */ }
  }
  folderInput.click();
});
folderInput.addEventListener("change", () => {
  const files = [...(folderInput.files || [])];
  if (!files.length) return;
  browserProjectFiles = new Map();
  let root = "";
  for (const f of files) {
    const rel = f.webkitRelativePath || f.name;
    const first = rel.split("/")[0];
    root = root || first;
    if (/\.(md|markdown|txt)$/i.test(rel)) browserProjectFiles.set(rel, f);
  }
  projectDir = null;
  $("folderPath").textContent = "Папка (в браузере): " + root;
  renderFileList();
});

// ------------------------------------------------------------------ find in document
let matchCache = { key: "", matches: [], current: -1 };

function escapeRegExp(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function computeMatches() {
  const doc = activeDoc();
  const query = $("findInput").value;
  const key = [doc ? doc.id : 0, doc ? doc.text : "", query, $("findRegex").checked, $("findCase").checked].join("\u0001");
  if (matchCache.key === key) return matchCache;
  matchCache = { key, matches: [], current: -1 };
  if (!doc || !query) return matchCache;
  let re;
  try {
    re = new RegExp($("findRegex").checked ? query : escapeRegExp(query), $("findCase").checked ? "g" : "gi");
  } catch (e) {
    $("findCount").textContent = "неверная регулярка";
    return matchCache;
  }
  let m;
  while ((m = re.exec(doc.text)) !== null) {
    matchCache.matches.push({ index: m.index, end: m.index + m[0].length });
    if (m[0].length === 0) re.lastIndex += 1;
    if (matchCache.matches.length > 10000) break;
  }
  return matchCache;
}

function updateFindCount() {
  const cache = computeMatches();
  $("findCount").textContent = cache.matches.length
    ? `${cache.current + 1}/${cache.matches.length}`
    : "0/0";
}

function gotoMatch(i) {
  const cache = computeMatches();
  if (!cache.matches.length) { updateFindCount(); return; }
  cache.current = ((i % cache.matches.length) + cache.matches.length) % cache.matches.length;
  const m = cache.matches[cache.current];
  sourceInput.focus();
  sourceInput.selectionStart = m.index;
  sourceInput.selectionEnd = m.end;
  const line = sourceInput.value.slice(0, m.index).split("\n").length - 1;
  const lineHeight = (settings.fontSize || 14) * 1.55;
  sourceInput.scrollTop = Math.max(0, line * lineHeight - lineHeight * 2);
  syncEditorScroll();
  updateFindCount();
}

function toggleFindBar(show) {
  const bar = $("findBar");
  bar.hidden = show === undefined ? !bar.hidden : !show;
  if (!bar.hidden) { updateFindCount(); $("findInput").focus(); $("findInput").select(); }
  else { sourceInput.focus(); }
}

$("findButton").addEventListener("click", () => toggleFindBar());
$("findCloseButton").addEventListener("click", () => toggleFindBar(false));
$("findInput").addEventListener("input", () => { matchCache.key = ""; matchCache.current = -1; updateFindCount(); });
$("findInput").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); gotoMatch(matchCache.current + 1); }
  if (e.key === "Escape") toggleFindBar(false);
});
$("findPrevButton").addEventListener("click", () => gotoMatch(matchCache.current - 1));
$("findNextButton").addEventListener("click", () => gotoMatch(matchCache.current + 1));
$("replaceInput").addEventListener("keydown", (e) => { if (e.key === "Enter") $("replaceButton").click(); });

$("replaceButton").addEventListener("click", () => {
  const cache = computeMatches();
  if (!cache.matches.length) return;
  const m = cache.matches[Math.max(0, cache.current)];
  sourceInput.setRangeText($("replaceInput").value, m.index, m.end, "end");
  matchCache.key = "";
  onEditorInput();
  gotoMatch(cache.current);
});

$("replaceAllButton").addEventListener("click", () => {
  const doc = activeDoc();
  if (!doc) return;
  const query = $("findInput").value;
  if (!query) return;
  let re;
  try {
    re = new RegExp($("findRegex").checked ? query : escapeRegExp(query), $("findCase").checked ? "g" : "gi");
  } catch (e) { return; }
  const replacement = $("replaceInput").value;
  const next = $("findRegex").checked
    ? doc.text.replace(re, replacement)
    : doc.text.replace(re, () => replacement);
  const count = (doc.text.match(re) || []).length;
  const cursor = sourceInput.selectionStart || 0;
  sourceInput.value = next;
  sourceInput.selectionStart = sourceInput.selectionEnd = Math.min(cursor, next.length);
  matchCache.key = "";
  onEditorInput();
  setStatus(`Заменено совпадений: ${count}`);
});

// ------------------------------------------------------------------ project search dialog
function projectFolder() {
  const doc = activeDoc();
  return projectDir || (doc && doc.path ? dirName(doc.path) : null);
}

function openSearchDialog() {
  const folder = projectFolder();
  $("searchFolderPath").textContent = folder || "Папка не выбрана — выберите папку слева.";
  $("searchDialog").showModal();
}

$("projectSearchButton").addEventListener("click", openSearchDialog);

async function runProjectSearch() {
  const folder = projectFolder();
  const list = $("projectResults");
  list.replaceChildren();
  if (!folder || !tauriInvoke) {
    const li = document.createElement("li");
    li.textContent = "Нужна папка проекта и запуск через Tauri.";
    list.appendChild(li);
    return [];
  }
  try {
    const results = await tauriInvoke("search_project", {
      dir: folder,
      query: $("projectQuery").value,
      useRegex: $("projectRegex").checked,
      caseSensitive: $("projectCase").checked,
    });
    if (!results.length) {
      const li = document.createElement("li");
      li.textContent = "Ничего не найдено.";
      list.appendChild(li);
    }
    for (const r of results) {
      const li = document.createElement("li");
      const btn = document.createElement("button");
      btn.type = "button";
      btn.textContent = `${baseName(r.path)}:${r.line} — ${r.text}`;
      btn.title = r.path;
      btn.addEventListener("click", async () => {
        $("searchDialog").close();
        await openFilePath(r.path, r.line);
      });
      li.appendChild(btn);
      list.appendChild(li);
    }
    return results;
  } catch (err) {
    const li = document.createElement("li");
    li.textContent = "Ошибка поиска: " + String(err);
    list.appendChild(li);
    return [];
  }
}
$("projectSearchRunButton").addEventListener("click", runProjectSearch);
$("projectQuery").addEventListener("keydown", (e) => { if (e.key === "Enter") runProjectSearch(); });

$("projectReplaceButton").addEventListener("click", async () => {
  const folder = projectFolder();
  if (!folder || !tauriInvoke) { setStatus("Сначала выберите папку проекта"); return; }
  const results = await runProjectSearch();
  const files = new Set(results.map((r) => r.path));
  if (!files.size) { setStatus("Сначала выполните поиск"); return; }
  if (!confirm(`Заменить во всех файлах папки? Будет затронуто файлов: ${files.size}. Перед заменой сохранятся снимки версий.`)) return;
  try {
    const changed = await tauriInvoke("replace_project", {
      dir: folder,
      query: $("projectQuery").value,
      replacement: $("projectReplacement").value,
      useRegex: $("projectRegex").checked,
      caseSensitive: $("projectCase").checked,
    });
    setStatus(`Заменено в файлах: ${changed}`);
    const doc = activeDoc();
    if (doc && doc.path && doc.path.startsWith(folder)) {
      const fresh = await tauriInvoke("read_text_file", { path: doc.path });
      doc.text = fresh;
      doc.savedText = fresh;
      sourceInput.value = fresh;
      onEditorInput();
    }
    runProjectSearch();
  } catch (err) {
    setStatus("Не удалось заменить: " + String(err));
  }
});

// ------------------------------------------------------------------ history dialog
async function refreshSnapshots() {
  const list = $("snapshotList");
  list.replaceChildren();
  const doc = activeDoc();
  if (!doc || !doc.path || !tauriInvoke) {
    const li = document.createElement("li");
    li.textContent = "Сначала сохраните документ в файл.";
    list.appendChild(li);
    return;
  }
  let snaps = [];
  try { snaps = await tauriInvoke("list_snapshots", { path: doc.path }); } catch (e) {}
  if (!snaps.length) {
    const li = document.createElement("li");
    li.textContent = "Снимков пока нет.";
    list.appendChild(li);
    return;
  }
  for (const s of snaps) {
    const li = document.createElement("li");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = `${new Date(s.modified_ms).toLocaleString("ru-RU")} · ${(s.len / 1024).toFixed(1)} KB`;
    btn.title = s.path;
    btn.addEventListener("click", async () => {
      if (!confirm("Восстановить эту версию? Текущий текст сначала сохранится снимком.")) return;
      try {
        await tauriInvoke("save_snapshot", { path: doc.path, content: doc.text });
        const text = await tauriInvoke("read_text_file", { path: s.path });
        doc.text = text;
        sourceInput.value = text;
        sourceInput.selectionStart = sourceInput.selectionEnd = 0;
        onEditorInput();
        $("historyDialog").close();
        setStatus("Версия восстановлена (ещё не сохранена в файл)");
      } catch (err) { setStatus("Не удалось восстановить: " + String(err)); }
    });
    li.appendChild(btn);
    const del = document.createElement("button");
    del.type = "button";
    del.className = "row-actions btn btn-small";
    del.textContent = "Удалить";
    del.addEventListener("click", async () => {
      if (!confirm("Удалить этот снимок?")) return;
      try {
        await tauriInvoke("delete_snapshot", { path: s.path });
        refreshSnapshots();
      } catch (err) { setStatus(String(err)); }
    });
    li.appendChild(del);
    list.appendChild(li);
  }
}

$("historyButton").addEventListener("click", () => {
  refreshSnapshots();
  $("historyDialog").showModal();
});
$("historyRefreshButton").addEventListener("click", refreshSnapshots);
$("snapshotNowButton").addEventListener("click", async () => {
  const doc = activeDoc();
  if (!doc || !doc.path || !tauriInvoke) { setStatus("Сначала сохраните документ в файл"); return; }
  try {
    await tauriInvoke("save_snapshot", { path: doc.path, content: doc.text });
    setStatus("Снимок сохранён");
    refreshSnapshots();
  } catch (err) { setStatus("Не удалось сохранить снимок: " + String(err)); }
});

// ------------------------------------------------------------------ exports
async function exportDocument(format) {
  const doc = activeDoc();
  if (!doc) return;
  syncActiveFromEditor();
  if (!tauriInvoke) {
    if (format === "html") downloadText(doc.text, suggestedFileName(doc).replace(/\.md$/, ".html"), "text/plain;charset=utf-8");
    else setStatus("Экспорт доступен только в приложении Tauri");
    return;
  }
  try {
    const stem = stripExtension(suggestedFileName(doc));
    const result = await tauriInvoke("export_binary", {
      source: doc.text,
      format,
      title: stem,
      baseDir: doc.path ? dirName(doc.path) : projectDir,
    });
    downloadBytes(base64ToBytes(result.content_base64), result.filename, result.mime);
    setStatus("Сохранено: " + result.filename);
  } catch (err) {
    setStatus("Не удалось экспортировать: " + String(err));
  }
}
$("exportHtmlButton").addEventListener("click", () => exportDocument("html"));
$("exportDocxButton").addEventListener("click", () => exportDocument("docx"));
$("exportEpubButton").addEventListener("click", () => exportDocument("epub"));
$("exportPdfButton").addEventListener("click", () => {
  try { previewFrame.contentWindow.print(); }
  catch (e) { setStatus("Печать из превью недоступна в этом окне"); }
});

// ------------------------------------------------------------------ drag & drop / paste images
async function insertImagePath(relativeName, alt) {
  const snippet = `<image src="${relativeName}" alt="${alt.replace(/"/g, "")}" />\n`;
  insertAtCursor(snippet);
}

async function handleDroppedPaths(paths) {
  const doc = activeDoc();
  for (const p of paths) {
    const ext = (p.split(".").pop() || "").toLowerCase();
    if (["md", "markdown", "txt"].includes(ext)) {
      await openFilePath(p);
    } else if (["png", "jpg", "jpeg", "gif", "webp", "svg"].includes(ext)) {
      const destDirBase = doc && doc.path ? dirName(doc.path) : projectDir;
      if (!destDirBase || !tauriInvoke) {
        setStatus("Сначала сохраните документ или выберите папку проекта");
        continue;
      }
      try {
        const sep = destDirBase.includes("\\") ? "\\" : "/";
        const name = await tauriInvoke("copy_asset", { sourcePath: p, destDir: destDirBase + sep + "assets" });
        await insertImagePath("assets/" + name, stripExtension(name));
      } catch (err) { setStatus("Не удалось вставить картинку: " + String(err)); }
    }
  }
}

if (window.__TAURI__ && window.__TAURI__.event && window.__TAURI__.event.listen) {
  window.__TAURI__.event.listen("tauri://drag-drop", (event) => {
    const paths = (event.payload && event.payload.paths) || [];
    handleDroppedPaths(paths);
  }).catch(() => {});
}

window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", async (e) => {
  if (e.target === previewFrame) return;
  e.preventDefault();
  const files = [...(e.dataTransfer.files || [])];
  for (const file of files) {
    if (/\.(md|markdown|txt)$/i.test(file.name)) {
      await openFileObject(file);
    } else if (/^image\//.test(file.type) && tauriInvoke) {
      const doc = activeDoc();
      const destDirBase = doc && doc.path ? dirName(doc.path) : projectDir;
      if (!destDirBase) { setStatus("Сначала сохраните документ или выберите папку проекта"); continue; }
      const buf = new Uint8Array(await file.arrayBuffer());
      const ext = (file.name.split(".").pop() || "png").toLowerCase();
      const sep = destDirBase.includes("\\") ? "\\" : "/";
      try {
        const name = await tauriInvoke("save_binary_asset", {
          destDir: destDirBase + sep + "assets",
          extension: ext,
          contentBase64: bytesToBase64(buf),
        });
        await insertImagePath("assets/" + name, stripExtension(name));
      } catch (err) { setStatus("Не удалось вставить картинку: " + String(err)); }
    }
  }
});

sourceInput.addEventListener("paste", async (e) => {
  if (!tauriInvoke) return;
  const items = [...((e.clipboardData && e.clipboardData.items) || [])];
  const imageItem = items.find((i) => i.type.startsWith("image/"));
  if (!imageItem) return;
  const file = imageItem.getAsFile();
  if (!file) return;
  const doc = activeDoc();
  const destDirBase = doc && doc.path ? dirName(doc.path) : projectDir;
  if (!destDirBase) return; // let the text paste happen instead
  e.preventDefault();
  const buf = new Uint8Array(await file.arrayBuffer());
  const ext = (file.type.split("/")[1] || "png").replace("jpeg", "jpg");
  const sep = destDirBase.includes("\\") ? "\\" : "/";
  try {
    const name = await tauriInvoke("save_binary_asset", {
      destDir: destDirBase + sep + "assets",
      extension: ext,
      contentBase64: bytesToBase64(buf),
    });
    await insertImagePath("assets/" + name, stripExtension(name));
    setStatus("Картинка вставлена из буфера обмена");
  } catch (err) { setStatus("Не удалось вставить картинку: " + String(err)); }
});

// ------------------------------------------------------------------ external change watcher
setInterval(async () => {
  const doc = activeDoc();
  if (!doc || !doc.path || !tauriInvoke || !doc.fileStamp) return;
  if (!document.hasFocus()) return;
  try {
    const info = await tauriInvoke("file_info", { path: doc.path });
    if (info && info.modified_ms !== doc.fileStamp.modified_ms) {
      $("externalBanner").hidden = false;
    }
  } catch (e) { /* file may be gone; banner logic stays silent */ }
}, 2500);

$("externalReloadButton").addEventListener("click", async () => {
  const doc = activeDoc();
  if (!doc || !doc.path || !tauriInvoke) return;
  try {
    const text = await tauriInvoke("read_text_file", { path: doc.path });
    doc.text = text;
    doc.savedText = text;
    try { doc.fileStamp = await tauriInvoke("file_info", { path: doc.path }); } catch (e) {}
    sourceInput.value = text;
    $("externalBanner").hidden = true;
    updateTabBar();
    updateHighlight();
    updateLineNumbers();
    renderNow();
  } catch (err) { setStatus("Не удалось перезагрузить: " + String(err)); }
});
$("externalKeepButton").addEventListener("click", async () => {
  const doc = activeDoc();
  $("externalBanner").hidden = true;
  if (doc && doc.path && tauriInvoke) {
    try { doc.fileStamp = await tauriInvoke("file_info", { path: doc.path }); } catch (e) {}
  }
  setStatus("Оставлен ваш текст на экране");
});

// ------------------------------------------------------------------ resize panes
(function initResize() {
  const handle = $("resizeHandle");
  let dragging = false;
  function setPercent(pct) {
    settings.editorPercent = Math.max(18, Math.min(82, pct));
    layout.style.setProperty("--editor-percent", settings.editorPercent + "%");
    saveSettings();
  }
  handle.addEventListener("pointerdown", (e) => {
    dragging = true;
    handle.setPointerCapture(e.pointerId);
    e.preventDefault();
  });
  handle.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    const rect = layout.getBoundingClientRect();
    const pct = ((e.clientX - rect.left) / rect.width) * 100;
    setPercent(pct);
  });
  handle.addEventListener("pointerup", () => { dragging = false; });
  handle.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") { setPercent(settings.editorPercent - 3); e.preventDefault(); }
    if (e.key === "ArrowRight") { setPercent(settings.editorPercent + 3); e.preventDefault(); }
  });
})();

$("sidebarToggle").addEventListener("click", () => {
  settings.sidebarHidden = !settings.sidebarHidden;
  workspace.classList.toggle("sidebar-hidden", settings.sidebarHidden);
  saveSettings();
});

// Export dropdown menu (minimal top bar: one button opens the menu).
(function initExportMenu() {
  const btn = $("exportMenuButton");
  const menu = $("exportMenu");
  if (!btn || !menu) return;
  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    menu.hidden = !menu.hidden;
  });
  menu.addEventListener("click", (e) => {
    if (e.target.closest("button")) menu.hidden = true;
  });
  document.addEventListener("click", (e) => {
    if (!menu.hidden && !menu.contains(e.target)) menu.hidden = true;
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") menu.hidden = true;
  });
})();
$("previewFullButton").addEventListener("click", () => {
  layout.classList.toggle("preview-full");
  layout.classList.remove("editor-full");
});
$("zoomInButton").addEventListener("click", () => { settings.zoom = Math.min(200, (settings.zoom || 100) + 10); applyZoom(); saveSettings(); });
$("zoomOutButton").addEventListener("click", () => { settings.zoom = Math.max(50, (settings.zoom || 100) - 10); applyZoom(); saveSettings(); });

// ------------------------------------------------------------------ settings controls
$("themeSelect").addEventListener("change", () => { settings.theme = $("themeSelect").value; saveSettings(); applyThemeChrome(); renderNow(); });
$("fontSizeRange").addEventListener("input", () => {
  settings.fontSize = parseInt($("fontSizeRange").value, 10);
  $("fontSizeLabel").textContent = settings.fontSize;
  editorWrap.style.setProperty("--editor-font", settings.fontSize + "px");
  saveSettings();
});
$("wrapToggle").addEventListener("change", () => {
  settings.wrap = $("wrapToggle").checked;
  editorScroll.classList.toggle("no-wrap", !settings.wrap);
  sourceInput.setAttribute("wrap", settings.wrap ? "soft" : "off");
  saveSettings();
  updateHighlight();
});
$("autosaveSelect").addEventListener("change", () => {
  settings.autosaveMs = parseInt($("autosaveSelect").value, 10);
  saveSettings();
  scheduleAutosave();
});
jsToggle.addEventListener("change", () => { settings.js = jsToggle.checked; saveSettings(); renderNow(); });

// ------------------------------------------------------------------ global shortcuts
window.addEventListener("keydown", (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (!mod) return;
  const key = e.key.toLowerCase();
  if (key === "s") { e.preventDefault(); saveDocument(e.shiftKey); }
  else if (key === "o") { e.preventDefault(); openButton.click(); }
  else if (key === "n") { e.preventDefault(); newButton.click(); }
  else if (key === "f") { e.preventDefault(); toggleFindBar(true); }
  else if (key === "b") { e.preventDefault(); sidebarToggle.click(); }
  else if (key === "p") { e.preventDefault(); $("exportPdfButton").click(); }
});

window.addEventListener("beforeunload", (e) => {
  if (documents.some((d) => d.text !== d.savedText)) {
    e.preventDefault();
    e.returnValue = "";
  }
});

// ------------------------------------------------------------------init
lineNumbersInner.style.whiteSpace = "pre";

let initialText = SAMPLE;
let initialSaved = SAMPLE;
try {
  const draft = JSON.parse(localStorage.getItem("emd:draft:initial") || "null");
  if (draft && typeof draft.text === "string" && draft.text.trim()) {
    initialText = draft.text;
    initialSaved = SAMPLE;
  }
} catch (e) {}
const initialDoc = createDocument({
  title: "Пример документа",
  text: initialText,
  savedText: initialSaved,
});
activeDocId = initialDoc.id;
sourceInput.value = initialDoc.text;
applySettings();
updateTabBar();
renderRecents();
renderFileList();
updateHighlight();
updateLineNumbers();
fillFrontmatter(true);
loadCatalog(null);
renderNow();
sourceInput.focus();
sourceInput.selectionStart = 0;
sourceInput.selectionEnd = 0;
sourceInput.scrollTop = 0;
sourceInput.scrollLeft = 0;
syncEditorScroll();
