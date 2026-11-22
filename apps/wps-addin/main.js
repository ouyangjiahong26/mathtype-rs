// MathTypeRs WPS 文字 add-in.
//
// All equation work is delegated to the local conversion bridge (mathtype-rs --serve).
// The add-in itself only reads the current selection, talks to the bridge over HTTP,
// and puts the result back into the document.
//
// Written in ES5 on purpose: the WPS embedded browser is an older Chromium build,
// where `fetch` promises can stay pending forever, so XMLHttpRequest is used instead.

// Single source of truth for the bridge address.
var BRIDGE_BASE = 'http://127.0.0.1:8760';

// Command the user has to run when the bridge is not reachable.
var BRIDGE_COMMAND = 'mathtype-rs --serve 8760';

// The add-in version. install.ps1 replaces the placeholder with the resolved
// workspace version in the installed copies; the untouched source copy reports
// itself as not installed.
var ADDIN_VERSION = '__MATHTYPE_RS_VERSION__';

function addinVersion() {
  return ADDIN_VERSION.indexOf('__MATHTYPE_RS_') === 0 ? '未安装' : ADDIN_VERSION;
}

// ProgID of the equation OLE server. When it is registered, "插入公式" embeds
// an editable equation object instead of a flat picture.

// The JS Core exposes the application as `window.wps` (alias of `window.Application`).
function hostApp() {
  return window.wps || window.Application;
}

function bridgeUnreachableMessage(detail) {
  return '无法连接本地转换服务 ' + BRIDGE_BASE + '。\n' +
    '请先运行：' + BRIDGE_COMMAND + '\n\n' +
    '详细信息：' + detail;
}

// Network errors have no status, HTTP errors carry one plus the bridge's own
// message. Keeping both on the error lets every command say which happened
// instead of blaming a stopped service for a 500.
function bridgeHttpError(status, body) {
  var error = new Error(body || ('HTTP ' + status));
  error.status = status;
  error.body = body || '';
  return error;
}

function bridgeNetworkError() {
  var error = new Error('网络错误');
  error.unreachable = true;
  return error;
}

function bridgeFailureMessage(error) {
  if (!error) return '转换服务返回错误。';
  if (error.unreachable) return bridgeUnreachableMessage(error.message);
  if (typeof error.status === 'number') {
    var title = error.status >= 500 ? '转换服务返回服务器错误' : '转换服务拒绝了请求';
    if (error.body) return title + '（HTTP ' + error.status + '）。\n\n' + error.body;
    return title + '（HTTP ' + error.status + '）。';
  }
  return '转换服务返回错误：' + (error.message || error);
}

// ---------------------------------------------------------------------------
// Bridge HTTP helpers (callback style, XMLHttpRequest only)
// ---------------------------------------------------------------------------

// XMLHttpRequest reports a network failure twice: readystatechange with status 0
// first, then `error` (or `timeout`). Answer the caller once, on the first
// terminal event, and treat status 0 as an unreachable bridge rather than HTTP 0.
function bridgeArm(xhr, onDone) {
  var settled = false;
  function finish(err, response) {
    if (settled) return;
    settled = true;
    onDone(err, response || null);
  }
  xhr.onreadystatechange = function () {
    if (xhr.readyState !== 4) return;
    if (xhr.status === 0) { finish(bridgeNetworkError(), null); return; }
    if (xhr.status === 200) { finish(null, xhr); return; }
    finish(bridgeHttpError(xhr.status, xhr.responseText), null);
  };
  xhr.onerror = function () { finish(bridgeNetworkError(), null); };
  xhr.ontimeout = function () { finish(bridgeNetworkError(), null); };
}

function bridgeText(err, response) {
  return response ? response.responseText : null;
}

// GET a text resource. onDone(err, text).
function bridgeGet(path, onDone) {
  var xhr = new XMLHttpRequest();
  xhr.open('GET', BRIDGE_BASE + path, true);
  bridgeArm(xhr, function (err, response) { onDone(err, bridgeText(err, response)); });
  xhr.send();
}

// POST a text body to /convert and receive text. onDone(err, text).
function bridgePostText(query, body, onDone) {
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/convert?' + query, true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  bridgeArm(xhr, function (err, response) { onDone(err, bridgeText(err, response)); });
  xhr.send(body);
}

// POST a text body to /convert and receive raw bytes as a binary string.
// `charset=x-user-defined` makes the browser hand back each byte as one char.
// onDone(err, binaryString).
function bridgePostBinary(query, body, onDone) {
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/convert?' + query, true);
  xhr.overrideMimeType('text/plain; charset=x-user-defined');
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  bridgeArm(xhr, function (err, response) { onDone(err, bridgeText(err, response)); });
  xhr.send(body);
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

function selectionLatex() {
  var sel = hostApp().Selection;
  var text = sel.Text;
  return text ? text : '';
}

function isBlank(s) {
  return !s || s.replace(/\s/g, '') === '';
}

function tempPath(extension) {
  var dir = '';
  try { dir = hostApp().Env.GetTempPath(); } catch (e) { dir = ''; }
  if (!dir) dir = '';
  // Append the separator the platform actually uses: GetTempPath returns a
  // Windows path on Windows hosts and a POSIX path on the Linux ones.
  if (dir && !/[\\\/]$/.test(dir)) dir += dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + 'mathtype-rs-' + new Date().getTime() + extension;
}

function tempPngPath() {
  return tempPath('.png');
}

function stripExtension(name) {
  var dot = name.lastIndexOf('.');
  return dot > 0 ? name.substring(0, dot) : name;
}

// FullName may come back from the host with different case (Windows) or
// separators than the path captured at the start of the command.
function sameDocumentPath(one, other) {
  if (!one || !other) return false;
  var left = one.replace(/\\/g, '/');
  var right = other.replace(/\\/g, '/');
  if (/^[A-Za-z]:\//.test(left) || /^[A-Za-z]:\//.test(right)) {
    left = left.toLowerCase();
    right = right.toLowerCase();
  }
  return left === right;
}

function writeBinaryFile(path, data) {
  hostApp().FileSystem.writeAsBinaryString(path, data);
}

function removeTempFile(path) {
  try { hostApp().FileSystem.Remove(path); } catch (e) { /* the temp directory is not precious */ }
}

// ---------------------------------------------------------------------------
// Ribbon callbacks
// ---------------------------------------------------------------------------

// Icons for the ribbon buttons. WPS's `image` attribute only names built-in
// icons, so custom artwork reaches the ribbon through getImage, whose result is
// a path relative to the add-in root. One 32x32 PNG serves both sizes WPS
// draws: 32 px for large buttons and 16 px for normal ones.
var RIBBON_ICONS = {
  btnInsertInline: 'images/insert_inline.png',
  btnInsertDisplay: 'images/insert_display.png',
  btnInsertNumberedRight: 'images/insert_numbered_right.png',
  btnInsertNumberedLeft: 'images/insert_numbered_left.png',
  btnInsertChapterBreak: 'images/chapter_break.png',
  btnInsertSectionBreak: 'images/section_break.png',
  btnCrossReference: 'images/cross_reference.png',
  btnNumberEquations: 'images/numbering_settings.png',
  btnEditEquation: 'images/edit_equation.png',
  btnCopyEquation: 'images/copy_equation.png',
  btnEquationToLatex: 'images/to_latex.png',
  btnExportPng: 'images/export_png.png',
  btnBatchConvert: 'images/batch_convert.png',
  btnExportHtml: 'images/export_html.png',
  btnCheckBridge: 'images/check_bridge.png'
};

function GetImage(control) {
  // WPS hands the control over with a capitalised Id; accept the lower-case
  // spelling too, as some builds use it.
  var id = control && (control.Id || control.id);
  return RIBBON_ICONS[id] || '';
}

// Called once when WPS finishes loading the add-in's ribbon.
// The single health probe issued here is the bridge log line that proves the
// add-in was loaded.
function OnAddinLoad(ribbonUI) {
  bridgeGet('/health?src=wps-addin', function (err, body) {
    if (err) {
      console.error('[MathTypeRs] bridge health probe failed: ' + err.message);
    } else {
      console.log('[MathTypeRs] bridge health probe ok: ' + body);
    }
  });
  registerActivationEvents();
  return true;
}

// ---------------------------------------------------------------------------
// Insert commands, modelled on MathType's tab: inline, display, numbered left
// and right. Each opens the desktop editor (through the bridge) for a new
// equation and inserts the result as a real equation OBJECT in MathType's own
// format (ProgID Equation.DSMT4, an MTEF stream inside a compound file plus a
// rendered preview), so MathType users can edit the same equations. Because the
// host cannot create such an object directly, the add-in leaves a marker text
// in the document; the bridge replaces it at the file level and the document
// is reopened.
// ---------------------------------------------------------------------------

var inserting = false;

// The 1-based number of the paragraph the caret sits in, counted the way the host
// counts (document order, table cells included) — the same order the bridge's index
// walks, which is what lets it place an insertion by number alone.
function caretParagraphIndex(app) {
  var sel = app.Selection;
  var start = null;
  try { start = sel.Paragraphs.Item(1).Range.Start; } catch (e) { return 0; }
  if (start === null) return 0;
  var paragraphs = app.ActiveDocument.Paragraphs;
  var count = paragraphs.Count;
  for (var i = 1; i <= count; i++) {
    var paragraph;
    try { paragraph = paragraphs.Item(i); } catch (e2) { continue; }
    var paragraphStart = null;
    try { paragraphStart = paragraph.Range.Start; } catch (e3) { paragraphStart = null; }
    if (paragraphStart !== null && paragraphStart === start) return i;
  }
  return 0;
}

// POST /compose and answer with the LaTeX the user typed in the editor.
function bridgeCompose(onDone) {
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/compose', true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 3600000;
  bridgeArm(xhr, function (err, response) {
    if (err) { onDone(err, null); return; }
    try {
      var answer = JSON.parse(response.responseText);
      onDone(null, answer.latex || '');
    } catch (e) {
      onDone(new Error('编辑器返回了无法解析的结果：' + (e && e.message ? e.message : e)), null);
    }
  });
  xhr.send('');
}

// The bridge makes the object at the file level and answers with a receipt.
function bridgeObjectize(path, latex, form, para, onDone) {
  var query = '/objectize?path=' + encodeURIComponent(path) +
    '&latex=' + encodeURIComponent(latex) +
    '&progid=' + encodeURIComponent('Equation.DSMT4') +
    '&form=' + encodeURIComponent(form) +
    '&para=' + para;
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + query, true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  // Writing the file is quick. A hung bridge must not leave the document closed
  // for long, so this request times out like a network failure and reopens it.
  xhr.timeout = 60000;
  bridgeArm(xhr, function (err) { onDone(err || null); });
  xhr.send('');
}

// Insert one equation object in the requested form.
function insertEquationObject(form) {
  if (inserting) return;
  if (activating) { alert('公式正在编辑器中编辑，请保存或取消后再插入。'); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再插入公式。');
    return;
  }
  // The bridge edits the file on disk; unsaved WPS-side edits would be discarded.
  var unsaved = true;
  try { unsaved = doc.Saved === false; } catch (e0) { unsaved = false; }
  if (unsaved) {
    var go = false;
    try { go = wps.confirm('WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n插入公式将以磁盘上的版本为准并重新打开，未保存的修改会丢弃。继续吗？'); } catch (e1) { go = true; }
    if (!go) return;
  }
  inserting = true;
  bridgeCompose(function (err, latex) {
    if (err) { inserting = false; alert(bridgeFailureMessage(err)); return; }
    if (isBlank(latex)) { inserting = false; return; } // empty session: nothing to insert
    // The caret's paragraph number, as the host counts paragraphs; the bridge places the
    // object there (inline) or in a new paragraph after it (display and numbered). Nothing
    // is typed or saved in WPS, so WPS's writer never touches the document.
    var para = caretParagraphIndex(app);
    if (!para) {
      inserting = false;
      alert('无法定位插入点，请将光标放在正文段落中再试。');
      return;
    }
    var fullPath = doc.FullName;
    // The bridge replaces the file on disk. WPS keeps an open document locked on
    // Windows, so close it first to release the lock, then reopen it once the
    // write has finished or failed.
    if (!closeDocumentForBridge(app, doc)) {
      inserting = false;
      alert('无法关闭文档，公式未插入。请关闭文档后重试。');
      return;
    }
    bridgeObjectize(fullPath, latex, form, para, function (err2) {
      inserting = false;
      var reopened = reopenDocument(app, fullPath);
      if (err2) {
        var failure = bridgeFailureMessage(err2);
        if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
        alert(failure);
        return;
      }
      if (!reopened) alert('公式已写入。' + closedDocumentMessage(fullPath));
    });
  });
}

// Close the document without saving so the bridge can rewrite the file, then
// turn WPS's alert setting back on for the reopen.
function closeDocumentForBridge(app, doc) {
  try {
    try { app.DisplayAlerts = 0; } catch (e) { /* not all builds expose it */ }
    doc.Saved = true;
    doc.Close(0);
    return true;
  } catch (e2) {
    return false;
  } finally {
    try { app.DisplayAlerts = 1; } catch (e3) { /* leave as is */ }
  }
}

function reopenDocument(app, fullPath) {
  try {
    app.Documents.Open(fullPath);
    return true;
  } catch (e) {
    return false;
  }
}

// The bridge is done with the file, but WPS does not have it open. Tell the user
// which file to open and why saving from WPS would damage it.
function closedDocumentMessage(fullPath) {
  return '文档处于关闭状态，请手动打开：' + fullPath +
    '\n（不要用 WPS「保存/另存」，那会重写整个文档并破坏 MathType 格式）';
}

function OnInsertInline(control) { insertEquationObject('inline'); }
function OnInsertDisplay(control) { insertEquationObject('display'); }
function OnInsertNumberedRight(control) { insertEquationObject('numbered-right'); }
function OnInsertNumberedLeft(control) { insertEquationObject('numbered-left'); }

// ---------------------------------------------------------------------------
// Numbering breaks: a hidden paragraph of reset fields, the same paragraph the
// Word add-in writes. The host cannot keep a paragraph the add-in inserted once
// the next command closes the document for the bridge, so the reset is written
// straight into the file, like every other command that edits the document.
// ---------------------------------------------------------------------------

// Insert one break paragraph after the caret's paragraph. The bridge numbers it by
// the resets already in the document and writes it hidden, so it takes no line on
// the page and never appears in print.
function insertBreak(kind) {
  if (inserting) return;
  if (activating) { alert('公式正在编辑器中编辑，请保存或取消后再插入复位段。'); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再插入编号复位段。');
    return;
  }
  // The bridge edits the file on disk; unsaved WPS-side edits would be discarded.
  var unsaved = true;
  try { unsaved = doc.Saved === false; } catch (e0) { unsaved = false; }
  if (unsaved) {
    var go = false;
    try { go = wps.confirm('WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n插入复位段将以磁盘上的版本为准并重新打开，未保存的修改会丢弃。继续吗？'); } catch (e1) { go = true; }
    if (!go) return;
  }
  // The caret's paragraph number, as the host counts paragraphs; the bridge places the
  // break after that paragraph. Nothing is typed or saved in WPS, so WPS's writer never
  // touches the document.
  var para = caretParagraphIndex(app);
  if (!para) {
    alert('无法定位插入点，请将光标放在正文段落中再试。');
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert('无法关闭文档，编号复位段未插入。请关闭文档后重试。');
    return;
  }
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/break?kind=' + kind + '&para=' + para +
    '&path=' + encodeURIComponent(fullPath) + '&out=' + encodeURIComponent(fullPath), true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 60000;
  bridgeArm(xhr, function (err, response) {
    inserting = false;
    var reopened = reopenDocument(app, fullPath);
    if (err) {
      var failure = bridgeFailureMessage(err);
      if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
      alert(failure);
      return;
    }
    var index = 0;
    try { index = JSON.parse(response.responseText).index || 0; } catch (e2) { index = 0; }
    var message = (kind === 'chapter' ? '下一章' : '下一节') + '复位段已插入' +
      (index ? '（第 ' + index + ' 个）' : '');
    if (!reopened) {
      alert(message + '。' + closedDocumentMessage(fullPath));
      return;
    }
    console.log('[MathTypeRs] ' + message);
  });
  xhr.send('');
}

function OnInsertChapterBreak(control) { insertBreak('chapter'); }
function OnInsertSectionBreak(control) { insertBreak('section'); }

function OnCheckBridge(control) {
  bridgeGet('/health', function (err, body) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    alert('转换服务正常（' + BRIDGE_BASE + '）：' + body + '\n加载项版本：' + addinVersion());
  });
}

// ---------------------------------------------------------------------------
// Object activation ("double-click to edit") — WPS on Linux has no OLE host, so
// the add-in asks the bridge to hand the object's equation to the desktop
// editor and gives back the updated document. Selected object + button always
// works; a real double-click works wherever WPS exposes the event.
// ---------------------------------------------------------------------------

// One editing round trip is in flight; further triggers are ignored.
var activating = false;

// Equations the bridge can edit: our own objects and MathType's (`Equation.DSMT4`).
function isOurEquationShape(shape) {
  try {
    var progId = shape.OLEFormat.ProgID;
    return !!progId && (progId.indexOf('MathTypeRs') === 0 || progId === 'Equation.DSMT4');
  } catch (e) {
    return false;
  }
}

// The 1-based ordinal of the MathTypeRs object under the selection, counting
// only such objects, or 0 when none is selected.
function selectedEquationOrdinal(app) {
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return 0;
  var sel = null;
  try {
    if (app.Selection && app.Selection.InlineShapes && app.Selection.InlineShapes.Count > 0) {
      sel = app.Selection.InlineShapes.Item(1);
    }
  } catch (e) { sel = null; }
  var ordinal = 0;
  var start = null;
  try { start = sel ? sel.Range.Start : null; } catch (e2) { start = null; }
  var count = doc.InlineShapes.Count;
  for (var i = 1; i <= count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e3) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    if (start !== null) {
      var shapeStart = null;
      try { shapeStart = shape.Range.Start; } catch (e4) { shapeStart = null; }
      if (shapeStart !== null && shapeStart === start) return ordinal;
    }
  }
  // Nothing (or nothing recognisable) selected: the only object still works.
  return ordinal === 1 ? 1 : 0;
}

// The bridge answers a session the user closed without saving with {"cancelled":true}.
function cancelledAnswer(response) {
  try {
    return !!(response && JSON.parse(response.responseText).cancelled);
  } catch (e) {
    return false;
  }
}

// Hand the object's equation to the editor through the bridge. WPS holds the open
// file locked on Windows, so the bridge edits a copy in the temp directory and the
// document stays open for the whole session. Only the write-back closes the
// document, and it is reopened at once, like the insert path.
function activateEquationObject(app, index) {
  if (activating) return;
  if (inserting) { alert('插入公式或编号复位正在进行，请完成后再编辑公式。'); return; }
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再编辑公式对象。');
    return;
  }
  var fullPath = doc.FullName;
  // Never call doc.Save() here: WPS's own writer re-serialises the whole document
  // (and that is what scrambles MathType documents). The bridge edits a copy of the
  // file on disk; the write-back asks before dropping anything WPS still holds.
  var copyPath = tempPath('.docx');
  // The bytes read here are also the baseline for the write-back check: WPS keeps
  // the document visible, so the user can edit it (and save) during the session.
  var originalBytes = null;
  try {
    originalBytes = hostApp().FileSystem.readAsBinaryString(fullPath);
    writeBinaryFile(copyPath, originalBytes);
  } catch (e2) {
    alert('无法创建文档副本，公式未进入编辑：' + copyPath);
    return;
  }
  // The document stays visible during the session, so anything typed into it is
  // replaced by the edited copy at the write-back; the check below asks first.
  activating = true;
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/activate?index=' + index +
    '&path=' + encodeURIComponent(copyPath) + '&out=' + encodeURIComponent(copyPath), true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 3600000; // the request lives as long as the editing session
  bridgeArm(xhr, function (err, response) {
    activating = false;
    if (err) {
      removeTempFile(copyPath);
      alert(bridgeFailureMessage(err));
      return;
    }
    if (cancelledAnswer(response)) {
      removeTempFile(copyPath);
      return;
    }
    // The add-in's own entries take turns, but another host command can still have
    // replaced the window; never write into a document this session did not start on.
    // Compare paths, not JS wrappers: the host may hand back a new wrapper for the
    // same open document, and Windows paths vary in case and separators.
    var current = null;
    try { current = app.ActiveDocument; } catch (e3) { current = null; }
    var samePath = false;
    try { samePath = !!current && sameDocumentPath(current.FullName, fullPath); } catch (e4) { samePath = false; }
    if (!samePath) {
      alert('文档已切换，编辑结果未写回。副本保留在：' + copyPath);
      return;
    }
    // The document stayed open, so the user may have typed into it, saved it, or
    // both. Detect saved changes by comparing the file with the staged copy, and
    // unsaved ones by the dirty flag. The staged bytes are dropped right after the
    // comparison so at most two copies of the document stay in memory.
    var onDisk = null;
    try { onDisk = hostApp().FileSystem.readAsBinaryString(fullPath); } catch (e5) { onDisk = null; }
    var changed = onDisk !== originalBytes;
    originalBytes = null;
    var unsavedNow = false;
    try { unsavedNow = current.Saved === false; } catch (e6) { unsavedNow = false; }
    if (changed || unsavedNow) {
      var commit = false;
      try {
        commit = wps.confirm('文档里有编辑公式期间产生的修改，或会话开始前就没保存的修改。\n写回编辑结果会丢弃它们并重新打开，继续吗？');
      } catch (e7) { commit = true; }
      if (!commit) {
        alert('编辑结果未写回，文档保持打开。副本保留在：' + copyPath);
        return;
      }
    }
    var edited;
    try {
      edited = hostApp().FileSystem.readAsBinaryString(copyPath);
    } catch (e8) {
      alert('无法读取编辑后的副本，原文档未改动。副本保留在：' + copyPath);
      return;
    }
    if (!closeDocumentForBridge(app, current)) {
      alert('无法关闭文档，编辑结果未写回。副本保留在：' + copyPath);
      return;
    }
    try {
      writeBinaryFile(fullPath, edited);
    } catch (e9) {
      var failure = '编辑结果无法写回：' + fullPath + '\n副本保留在：' + copyPath;
      if (!reopenDocument(app, fullPath)) failure += '\n\n' + closedDocumentMessage(fullPath);
      alert(failure);
      return;
    }
    removeTempFile(copyPath);
    if (!reopenDocument(app, fullPath)) alert('公式已更新。' + closedDocumentMessage(fullPath));
  });
  xhr.send('');
}

// Ribbon entry: copy the selected equation object to the system clipboard in
// all four formats (the bridge reads the object and writes the clipboard).
function OnCopyEquation(control) {
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再复制公式。');
    return;
  }
  var index = selectedEquationOrdinal(app);
  if (index === 0) {
    alert('请先点击选中一个 MathType 公式对象，再点"复制公式"。');
    return;
  }
  var fullPath = doc.FullName;
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/clipboard/write?path=' + encodeURIComponent(fullPath) +
    '&index=' + index, true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 30000;
  bridgeArm(xhr, function (err, response) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    try {
      var answer = JSON.parse(response.responseText);
      console.log('[MathTypeRs] 已复制：' + answer.latex);
    } catch (e) { /* the receipt is informational */ }
  });
  xhr.send('');
}

// Ribbon entry: edit the selected equation object.
function OnEditEquation(control) {
  var app = hostApp();
  var index = selectedEquationOrdinal(app);
  if (index === 0) {
    alert('请先点击选中一个 MathType 公式对象，再点“编辑公式”。');
    return;
  }
  activateEquationObject(app, index);
}

// Where WPS exposes them, hook the document events: a double click edits the
// object outright, and selecting one explains what to do.
function registerActivationEvents() {
  function hook(name, handler) {
    try {
      if (typeof wps !== 'undefined' && wps.ApiEvent && wps.ApiEvent.AddApiEventListener) {
        wps.ApiEvent.AddApiEventListener(name, handler);
        return true;
      }
    } catch (e) { /* fall through */ }
    try {
      if (typeof Application !== 'undefined' && Application.ApiEvent &&
          Application.ApiEvent.AddApiEventListener) {
        Application.ApiEvent.AddApiEventListener(name, handler);
        return true;
      }
    } catch (e2) { /* this build does not expose the event */ }
    return false;
  }
  var doubleClick = hook('WindowBeforeDoubleClick', function () {
    var app = hostApp();
    var index = selectedEquationOrdinal(app);
    if (index === 0) return;
    try { if (typeof wps !== 'undefined' && wps.ApiEvent) wps.ApiEvent.Cancel = true; } catch (e) {}
    // Closing the document inside the handler would leave the host dispatching
    // the double click against it, so wait until the event has returned.
    setTimeout(function () { activateEquationObject(app, index); }, 0);
  });
  var selection = hook('WindowSelectionChange', function () {
    var app = hostApp();
    if (selectedEquationOrdinal(app) > 0) {
      console.log('[MathTypeRs] 公式对象已选中：双击或点“编辑公式”进入编辑。');
    }
  });
  if (doubleClick || selection) {
    console.log('[MathTypeRs] 激活事件已注册（双击=' + doubleClick + '，选区=' + selection + '）。');
  }
}
