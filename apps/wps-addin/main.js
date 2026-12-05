// MathTypeRs WPS 文字 add-in.
//
// All equation work is delegated to the local conversion bridge (mathtype-rs --serve).
// The add-in itself only reads the current selection, talks to the bridge over HTTP,
// and puts the result back into the document.
//
// Written in ES5 on purpose: the WPS embedded browser is an older Chromium build,
// where `fetch` promises can stay pending forever, so XMLHttpRequest is used instead.

// The discovery file the running bridge writes. It names the port the system
// assigned and the bearer token every request must carry; without it the add-in
// falls back to the fixed address of older bridge versions.
var BRIDGE_PROTOCOL = 2;
var BRIDGE_DISCOVERY_FILE = 'bridge.json';
var BRIDGE_LEGACY_BASE = 'http://127.0.0.1:8760';

// The address of the last resolved endpoint, for the messages shown to the user.
var BRIDGE_BASE = BRIDGE_LEGACY_BASE;

// The user data directory, stamped by the installer. An unstamped source copy
// asks the host for the same directory at run time.
var BRIDGE_DATA_DIR = '__MATHTYPE_RS_DATA_DIR__';

// Command the user has to run when the bridge is not reachable.
var BRIDGE_COMMAND = 'mathtype-rs --serve 0';

// The platform this copy was installed for. The install scripts replace the
// placeholder; a copy WPS loads straight from the source tree keeps it and gets
// the two-platform explanation below.
var BRIDGE_PLATFORM = '__MATHTYPE_RS_BRIDGE_PLATFORM__';

// Where the bridge comes from on each platform, and how to check that entry.
// The unreachable message needs a next step, not just the manual command.
var BRIDGE_START_HINTS = {
  windows: '自启动项：HKCU 的 Run 键 MathTypeRsBridge，登录时启动转换桥。\n' +
    '查询：Get-ItemProperty \'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\' MathTypeRsBridge\n' +
    '手工排查：' + BRIDGE_COMMAND,
  linux: '自启动项：systemd 用户单元 mathtype-rs-bridge.service，登录时启动转换桥。\n' +
    '查询：systemctl --user status mathtype-rs-bridge\n' +
    '手工排查：' + BRIDGE_COMMAND
};

var BRIDGE_START_HINT_FALLBACK =
  '自启动项：Windows 上是 HKCU 的 Run 键 MathTypeRsBridge，Linux 上是 systemd 用户单元 mathtype-rs-bridge.service。\n' +
  '手工排查：' + BRIDGE_COMMAND;

function bridgeStartHint() {
  return BRIDGE_START_HINTS[BRIDGE_PLATFORM] || BRIDGE_START_HINT_FALLBACK;
}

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

function bridgeDataDirectory() {
  if (BRIDGE_DATA_DIR.indexOf('__MATHTYPE_RS_') !== 0) return BRIDGE_DATA_DIR;
  var base = '';
  try { base = hostApp().Env.GetAppDataPath(); } catch (e) { base = ''; }
  if (!base) return '';
  if (!/[\\\/]$/.test(base)) base += base.indexOf('\\') >= 0 ? '\\' : '/';
  return base + 'mathtype-rs';
}

function bridgeDiscoveryPath() {
  var directory = bridgeDataDirectory();
  if (!directory) return '';
  if (!/[\\\/]$/.test(directory)) {
    directory += directory.indexOf('\\') >= 0 ? '\\' : '/';
  }
  return directory + BRIDGE_DISCOVERY_FILE;
}

// Read the discovery file the bridge writes. The host's FileSystem API is
// synchronous, so this is a plain function, not a callback. A missing or
// unreadable file, or one written by an older protocol, answers null.
function readBridgeDiscovery() {
  var path = bridgeDiscoveryPath();
  if (!path) return null;
  var text = null;
  try {
    var fs = hostApp().FileSystem;
    text = fs.readAsString ? fs.readAsString(path) : fs.readAsBinaryString(path);
  } catch (e) {
    return null;
  }
  if (!text) return null;
  var data = null;
  try { data = JSON.parse(text); } catch (e2) { return null; }
  if (!data || data.protocol !== BRIDGE_PROTOCOL) return null;
  if (typeof data.port !== 'number' || data.port <= 0 || data.port > 65535) return null;
  if (typeof data.token !== 'string' || !data.token) return null;
  return {
    base: 'http://127.0.0.1:' + data.port,
    token: data.token,
    staging: typeof data.staging === 'string' ? data.staging : ''
  };
}

// The endpoint to use now. Discovery wins; the fixed legacy address is the
// fallback for a bridge that predates the file.
function bridgeEndpoint() {
  var discovery = readBridgeDiscovery();
  if (discovery) {
    BRIDGE_BASE = discovery.base;
    return discovery;
  }
  BRIDGE_BASE = BRIDGE_LEGACY_BASE;
  return { base: BRIDGE_LEGACY_BASE, token: '' };
}

function bridgeEndpointKey(endpoint) {
  return endpoint.base + '\n' + endpoint.token;
}

// The directory the bridge and the add-in stage documents in. A document the
// bridge rewrites is copied here, and the temporary copy is one of the
// bridge's allowed paths.
function bridgeStagingDirectory() {
  // The running bridge names its per-user staging directory in the discovery file.
  // A legacy bridge has no such field and keeps the old shared temporary directory.
  var discovery = readBridgeDiscovery();
  if (discovery && discovery.staging) return discovery.staging;
  // A legacy bridge has no per-user staging directory. Write the copy directly in the
  // temporary root and register it before /activate; a new bridge always supplies staging.
  var dir = '';
  try { dir = hostApp().Env.GetTempPath(); } catch (e) { dir = ''; }
  return dir.replace(/[\\\/]+$/, '');
}

function bridgeStagingPath(extension) {
  var dir = bridgeStagingDirectory();
  var sep = dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + sep + 'mathtype-rs-' + new Date().getTime() + extension;
}

function bridgeUnreachableMessage(detail) {
  return '无法连接本地转换服务 ' + BRIDGE_BASE + '。\n' +
    bridgeStartHint() + '\n\n' +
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

// Send one request to the current endpoint with its bearer token.
//
// A 401 means the bridge restarted with a new token, and a connection failure
// can mean it restarted on a new port. Both re-read the discovery file, and
// only a changed endpoint is worth a second attempt.
// settings: { contentType, timeout, binary }; onDone(err, xhr).
function bridgeXhr(method, path, body, settings, onDone) {
  settings = settings || {};
  var attempts = 0;
  function send() {
    var endpoint = bridgeEndpoint();
    var previous = bridgeEndpointKey(endpoint);
    var xhr = new XMLHttpRequest();
    xhr.open(method, endpoint.base + path, true);
    if (settings.contentType) xhr.setRequestHeader('Content-Type', settings.contentType);
    if (endpoint.token) xhr.setRequestHeader('Authorization', 'Bearer ' + endpoint.token);
    if (settings.binary) xhr.overrideMimeType('text/plain; charset=x-user-defined');
    if (settings.timeout) xhr.timeout = settings.timeout;
    bridgeArm(xhr, function (err, response) {
      if (err && attempts === 0 && (err.status === 401 || err.unreachable)) {
        attempts += 1;
        if (bridgeEndpointKey(bridgeEndpoint()) !== previous) {
          send();
          return;
        }
      }
      onDone(err, response);
    });
    xhr.send(body);
  }
  send();
}

// GET a text resource. onDone(err, text).
function bridgeGet(path, onDone) {
  bridgeXhr('GET', path, null, {}, function (err, response) {
    onDone(err, bridgeText(err, response));
  });
}

// GET raw bytes as a binary string. onDone(err, binaryString).
function bridgeGetBinary(path, onDone) {
  bridgeXhr('GET', path, null, { binary: true }, function (err, response) {
    onDone(err, bridgeText(err, response));
  });
}

// POST a text body to /convert and receive text. onDone(err, text).
function bridgePostText(query, body, onDone) {
  bridgeXhr('POST', '/convert?' + query, body,
    { contentType: 'text/plain; charset=utf-8' }, function (err, response) {
      onDone(err, bridgeText(err, response));
    });
}

// POST a text body to /convert and receive raw bytes as a binary string.
// `charset=x-user-defined` makes the browser hand back each byte as one char.
// onDone(err, binaryString).
function bridgePostBinary(query, body, onDone) {
  bridgeXhr('POST', '/convert?' + query, body,
    { contentType: 'text/plain; charset=utf-8', binary: true }, function (err, response) {
      onDone(err, bridgeText(err, response));
    });
}

// Register the document a following file-level command names, so the bridge
// allows that path even when the document lives outside the home directory.
function bridgeRegister(path, onDone) {
  bridgeXhr('POST', '/document/register?path=' + encodeURIComponent(path), '',
    { contentType: 'text/plain; charset=utf-8', timeout: 30000 }, function (err) {
      onDone(err || null);
    });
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
  btnModifyBreak: 'images/modify_break.png',
  btnCrossReference: 'images/cross_reference.png',
  btnNumberEquations: 'images/numbering_settings.png',
  btnEditEquation: 'images/edit_equation.png',
  btnCopyEquation: 'images/copy_equation.png',
  btnEquationToLatex: 'images/to_latex.png',
  btnLatexToEquation: 'images/to_equation.png',
  btnToggleTex: 'images/toggle.png',
  btnExportPng: 'images/export_png.png',
  btnFormatEquations: 'images/format_equations.png',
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
// host cannot create such an object directly, the bridge answers with a
// one-paragraph docx and the host imports it at the caret; the document stays
// open, so unsaved edits are kept.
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

// POST /compose?token=... and answer the editor's final result. The token publishes
// every save the editor makes while it stays open, so a save reaches the document
// before the editor closes.
function bridgeCompose(token, onDone) {
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + '/compose?token=' + encodeURIComponent(token), true);
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 3600000;
  bridgeArm(xhr, function (err, response) {
    if (err) { onDone(err, null); return; }
    try {
      onDone(null, JSON.parse(response.responseText));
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
  // Writing the file is quick. A hung bridge must not leave the document closed
  // for long, so this request times out like a network failure and reopens it.
  bridgeXhr('POST', query, '',
    { contentType: 'text/plain; charset=utf-8', timeout: 60000 },
    function (err) { onDone(err || null); });
}

// The host's file API writes one byte per character. Encoding the composed LaTeX
// as UTF-8 keeps non-ASCII text readable in the kept file; ASCII is unchanged.
function utf8BinaryString(text) {
  try { return unescape(encodeURIComponent(text)); } catch (e) { return text; }
}

// The composed LaTeX is everything the user typed in the editor. Keep it on disk
// when the insertion is abandoned, so a switched document or kept edits do not
// lose it too.
function keepComposedLatex(latex) {
  var path = tempPath('.tex');
  try {
    writeBinaryFile(path, utf8BinaryString(latex));
    return path;
  } catch (e) {
    return null;
  }
}

function abandonedInsertionMessage(reason, latex) {
  var path = keepComposedLatex(latex);
  if (!path) return reason + '\n\n编辑器结果也无法保存到临时文件，请重新插入。';
  return reason + '\n\n编辑器结果已保存到：' + path;
}

// Insert one equation object in the requested form.
// The bridge rewrites the file on disk, so an insert closes the document first and
// unsaved edits would be lost. Never offer to drop them: require a save and stop.
// A document opened in compatibility mode also reports itself unsaved.
function requireSavedDocument(doc, action) {
  var saved = true;
  try { saved = doc.Saved !== false; } catch (e) { saved = true; }
  if (saved) return true;
  alert('文档有未保存的修改（兼容模式打开也会这样标记）。\n' +
        action + '前请先保存文档（Ctrl+S）。\n' +
        '如果保存后仍被标记为未保存，请另存为 Word 文档（.docx）后重试。');
  return false;
}

// A bookmark name unique in the open document: MathType's ZEqnNum prefix and a
// six-digit number, the range its own objects use.
function freshEquationBookmark(doc) {
  for (var attempt = 0; attempt < 20; attempt++) {
    var digits = String(100000 + Math.floor(Math.random() * 900000));
    var name = 'ZEqnNum' + digits;
    try {
      if (doc.Bookmarks && typeof doc.Bookmarks.Exists === 'function' && doc.Bookmarks.Exists(name)) continue;
    } catch (e) { /* no bookmark collection on this build */ }
    return { name: name, id: parseInt(digits, 10) };
  }
  var fallback = Date.now() % 1000000;
  return { name: 'ZEqnNum' + fallback, id: fallback };
}

// POST /snippet and answer with the one-paragraph docx bytes and the preview's
// baseline in EMU.
function bridgeSnippet(form, latex, bookmark, onDone) {
  var query = '/snippet?latex=' + encodeURIComponent(latex) +
    '&form=' + encodeURIComponent(form);
  if (bookmark) {
    query += '&bookmark=' + encodeURIComponent(bookmark.name) +
      '&id=' + bookmark.id + '&number=1';
  }
  var xhr = new XMLHttpRequest();
  xhr.open('POST', BRIDGE_BASE + query, true);
  xhr.overrideMimeType('text/plain; charset=x-user-defined');
  xhr.setRequestHeader('Content-Type', 'text/plain; charset=utf-8');
  xhr.timeout = 60000;
  bridgeArm(xhr, function (err, response) {
    if (err) { onDone(err, null); return; }
    var baseline = 0;
    try {
      baseline = parseInt(response.getResponseHeader('X-MathType-Baseline-EMU') || '0', 10) || 0;
    } catch (e) { baseline = 0; }
    onDone(null, { bytes: response.responseText, baseline: baseline });
  });
  xhr.send('');
}

// A saved text may arrive as one byte per character; decode the UTF-8 the file holds.
function utf8FromBinaryString(binary) {
  try { return decodeURIComponent(escape(binary)); } catch (e) { return binary; }
}

function freshComposeBookmarkName() {
  return 'MTCompose' + Date.now() + Math.floor(Math.random() * 1000);
}

// The snippet one save produces: its docx bytes and, for numbered forms, the
// bookmark that wraps the number.
function fetchSnippet(form, latex, onDone) {
  var numbered = form === 'numbered-left' || form === 'numbered-right';
  var bookmark = numbered ? freshEquationBookmark(hostApp().ActiveDocument) : null;
  bridgeSnippet(form, latex, bookmark, function (err, snippet) {
    if (err) { onDone(err, null); return; }
    onDone(null, {
      bytes: snippet.bytes,
      baseline: snippet.baseline,
      numbered: numbered,
      bookmarkName: bookmark ? bookmark.name : null
    });
  });
}

// Remove the live session's anchor, optionally removing the equation itself when
// the session was cancelled.
function dropComposeAnchor(live, keepContent) {
  var doc = hostApp().ActiveDocument;
  try {
    if (!doc.Bookmarks || !doc.Bookmarks.Exists(live.bookmarkName)) return;
    var bookmark = doc.Bookmarks.Item(live.bookmarkName);
    if (keepContent) bookmark.Delete(); else bookmark.Range.Delete();
  } catch (e) { /* nothing to remove */ }
}

// Put the caret at the previous save's equation, deleting it first, so a later save
// replaces the equation instead of stacking another copy. The first save starts at
// the current caret.
function selectComposeAnchor(live, onDone) {
  var app = hostApp();
  if (!live.inserted) { onDone(null, app.Selection.Start); return; }
  try {
    var doc = app.ActiveDocument;
    var bookmark = doc.Bookmarks.Item(live.bookmarkName);
    var start = bookmark.Range.Start;
    bookmark.Range.Delete();
    doc.Range(start, start).Select();
    onDone(null, start);
  } catch (e) {
    onDone(new Error('无法定位上一次插入的公式：' + (e && e.message ? e.message : e)), 0);
  }
}

function markComposeAnchor(live, start, end) {
  try {
    if (end > start) {
      var doc = hostApp().ActiveDocument;
      doc.Bookmarks.Add(live.bookmarkName, doc.Range(start, end));
    }
  } catch (e) { /* the next save falls back to the caret */ }
}

// Import one save's snippet. Numbered forms get the host field update just for the
// new number's bookmark, with a whole-document fallback.
function applyComposeLatex(live, latex, onDone) {
  if (isBlank(latex)) { onDone(null); return; }
  live.applying = true;
  fetchSnippet(live.form, latex, function (err, snippet) {
    if (err) { live.applying = false; onDone(err); return; }
    var path = tempPath('.docx');
    try {
      writeBinaryFile(path, snippet.bytes);
    } catch (e2) {
      live.applying = false;
      onDone(new Error('无法写入临时片段：' + (e2 && e2.message ? e2.message : e2)));
      return;
    }
    selectComposeAnchor(live, function (err2, start) {
      if (err2) {
        removeTempFile(path);
        live.applying = false;
        onDone(err2);
        return;
      }
      var app = hostApp();
      try {
        app.Selection.InsertFile(path);
        var end = app.Selection.End;
        markComposeAnchor(live, start, end);
        live.inserted = true;
        live.lastLatex = latex;
        if (snippet.numbered) {
          try {
            app.ActiveDocument.Bookmarks.Item(snippet.bookmarkName).Range.Fields.Update();
          } catch (e3) {
            try { app.ActiveDocument.Fields.Update(); } catch (e4) { /* cached label */ }
          }
        }
        onDone(null);
      } catch (e5) {
        onDone(new Error('无法插入公式：' + (e5 && e5.message ? e5.message : e5)));
      } finally {
        removeTempFile(path);
        live.applying = false;
      }
    });
  });
}

// Poll the compose session for a save the editor published while it stays open.
function pollComposeSession(live) {
  if (live.done) return;
  bridgeGet('/session?token=' + encodeURIComponent(live.token), function (err, text) {
    if (live.done) return;
    var status = null;
    if (!err) {
      try { status = JSON.parse(text); } catch (e) { status = null; }
    }
    if (!status) {
      live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 500);
      return;
    }
    if (status.revision > live.appliedRevision && !live.applying) {
      bridgeGetBinary('/session/document?token=' + encodeURIComponent(live.token) +
        '&revision=' + status.revision, function (err2, binary) {
        if (live.done) return;
        if (err2) {
          live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 300);
          return;
        }
        live.appliedRevision = status.revision;
        applyComposeLatex(live, utf8FromBinaryString(binary), function () {
          if (!live.done) {
            live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 200);
          }
        });
      });
      return;
    }
    if (status.active) {
      live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 200);
    }
  });
}

// The editor closed: apply its last state, remove the temporary anchor, and clean up
// an insertion the user cancelled.
function finalizeCompose(live, answer) {
  if (live.applying) {
    setTimeout(function () { finalizeCompose(live, answer); }, 50);
    return;
  }
  if (answer.cancelled) {
    if (live.inserted) dropComposeAnchor(live, false);
    inserting = false;
    return;
  }
  if (isBlank(answer.latex)) {
    if (live.inserted) dropComposeAnchor(live, true);
    inserting = false;
    return;
  }
  if (!live.inserted || answer.latex !== live.lastLatex) {
    applyComposeLatex(live, answer.latex, function (err) {
      if (err) {
        inserting = false;
        alert(abandonedInsertionMessage('公式未插入。\n' + err.message, answer.latex));
        return;
      }
      dropComposeAnchor(live, true);
      inserting = false;
    });
    return;
  }
  dropComposeAnchor(live, true);
  inserting = false;
}

// Insert one equation object in the requested form. The editor publishes every save
// while it stays open, and each one is imported into the document, so Ctrl+S shows
// the equation without closing the editor and without saving the document.
function insertEquationObject(form) {
  if (inserting) return;
  if (activating) { alert('公式正在编辑器中编辑，请保存或取消后再插入。'); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc) return;
  // The object is imported into the open document, so a binary .wps/.doc cannot keep
  // it in a form the bridge reads back. An unsaved document may still be saved as .docx.
  var path = '';
  try { path = String(doc.Path || ''); } catch (e0) { path = ''; }
  var name = '';
  try { name = String(doc.FullName || ''); } catch (e1) { name = ''; }
  if (path && !/\.docx$/i.test(name)) {
    alert('进程内插入只支持 Word 文档（.docx）。请把文档另存为 .docx 后再插入。');
    return;
  }
  var token = 'compose-' + Date.now() + '-' + Math.floor(Math.random() * 1000000);
  var live = {
    token: token,
    form: form,
    bookmarkName: freshComposeBookmarkName(),
    inserted: false,
    applying: false,
    done: false,
    lastLatex: '',
    appliedRevision: 0,
    pollTimer: null
  };
  inserting = true;
  bridgeCompose(token, function (err, answer) {
    if (err) {
      live.done = true;
      if (live.pollTimer) { clearTimeout(live.pollTimer); live.pollTimer = null; }
      if (live.inserted) dropComposeAnchor(live, true);
      inserting = false;
      alert(bridgeFailureMessage(err));
      return;
    }
    live.done = true;
    if (live.pollTimer) { clearTimeout(live.pollTimer); live.pollTimer = null; }
    finalizeCompose(live, answer);
  });
  pollComposeSession(live);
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
    '\n（不要用 WPS“保存/另存”，那会重写整个文档并破坏 MathType 格式）';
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
  if (!requireSavedDocument(doc, '插入编号复位段')) return;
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
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) {
      inserting = false;
      var reopenedAfterRegister = reopenDocument(app, fullPath);
      var registerFailure = bridgeFailureMessage(registerErr);
      if (!reopenedAfterRegister) registerFailure += '\n\n' + closedDocumentMessage(fullPath);
      alert(registerFailure);
      return;
    }
    var query = '/break?kind=' + kind + '&para=' + para +
      '&path=' + encodeURIComponent(fullPath) + '&out=' + encodeURIComponent(fullPath);
    bridgeXhr('POST', query, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 60000 },
      function (err, response) {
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
  });
}

function OnInsertChapterBreak(control) { insertBreak('chapter'); }
function OnInsertSectionBreak(control) { insertBreak('section'); }

// Rewrite or delete the nearest chapter/section break before the caret. Like the
// insert commands, the bridge edits the file on disk, so the document is closed
// for the write and reopened afterwards.
function modifyBreak() {
  if (inserting) return;
  if (activating) { alert('公式正在编辑器中编辑，请保存或取消后再修改断点。'); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再修改章节断点。');
    return;
  }
  if (!requireSavedDocument(doc, '修改章节断点')) return;
  // An unrecognised answer must not fall back to a chapter change: the user typed
  // something else, so the command stops and says what it accepts.
  var operation = null;
  try {
    var askedOperation = window.prompt(
      '修改什么：chapter（章号）/ section（节号）/ delete（删除断点）',
      'chapter'
    );
    if (askedOperation === null) return;
    askedOperation = (askedOperation || '').replace(/\s/g, '').toLowerCase();
    if (askedOperation === 'chapter' || askedOperation === '章号' || askedOperation === '章') {
      operation = 'chapter';
    } else if (askedOperation === 'section' || askedOperation === '节号' || askedOperation === '节') {
      operation = 'section';
    } else if (askedOperation === 'delete' || askedOperation === 'del' ||
               askedOperation === '删除' || askedOperation === '删除断点') {
      operation = 'delete';
    }
  } catch (e) {
    operation = 'chapter';
  }
  if (operation === null) {
    alert('请输入 chapter（章号）、section（节号）或 delete（删除断点）。');
    return;
  }
  var query = '';
  if (operation === 'delete') {
    query = 'delete=1';
  } else {
    var value = null;
    try {
      value = window.prompt(
        operation === 'chapter' ? '新的章号（1 起的整数）' : '新的节号（1 起的整数）',
        '1'
      );
    } catch (e) { value = null; }
    if (value === null) return;
    value = (value || '').replace(/\s/g, '');
    if (!/^[1-9]\d*$/.test(value)) {
      alert('新值必须是 1 起的整数。');
      return;
    }
    query = operation + '=' + value;
  }
  var para = caretParagraphIndex(app);
  if (!para) {
    alert('无法定位插入点，请将光标放在正文段落中再试。');
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert('无法关闭文档，章节断点未修改。请关闭文档后重试。');
    return;
  }
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) {
      inserting = false;
      var reopenedAfterRegister = reopenDocument(app, fullPath);
      var registerFailure = bridgeFailureMessage(registerErr);
      if (!reopenedAfterRegister) registerFailure += '\n\n' + closedDocumentMessage(fullPath);
      alert(registerFailure);
      return;
    }
    var target = '/modify-break?para=' + para + '&' + query +
      '&path=' + encodeURIComponent(fullPath) + '&out=' + encodeURIComponent(fullPath);
    bridgeXhr('POST', target, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 60000 },
      function (err, response) {
        inserting = false;
        var reopened = reopenDocument(app, fullPath);
        if (err) {
          var failure = bridgeFailureMessage(err);
          if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
          alert(failure);
          return;
        }
        var at = 0;
        try { at = JSON.parse(response.responseText).at || 0; } catch (e2) { at = 0; }
        var message = operation === 'delete'
          ? '章节断点已删除' + (at ? '（第 ' + at + ' 个）' : '')
          : '断点已改为' + (operation === 'chapter' ? '章号 ' : '节号 ') + query.split('=')[1] +
            (at ? '（第 ' + at + ' 个）' : '');
        message += '，更新域后编号重排。';
        if (!reopened) {
          alert(message + '\n' + closedDocumentMessage(fullPath));
          return;
        }
        console.log('[MathTypeRs] ' + message);
      });
  });
}

function OnModifyBreak(control) { modifyBreak(); }

function OnCheckBridge(control) {
  bridgeGet('/health', function (err, body) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    alert('转换服务正常（' + BRIDGE_BASE + '）：' + body + '\n加载项版本：' + addinVersion());
  });
}

// Ribbon entry: put a REF field to a numbered equation at the caret's paragraph.
// The reference is written into the file, so the document is closed for the
// bridge write and reopened afterwards, like the chapter and section resets.
function OnCrossReference(control) {
  if (inserting) return;
  if (activating) {
    alert('公式正在编辑器中编辑，请保存或取消后再插入交叉引用。');
    return;
  }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再执行“交叉引用”。');
    return;
  }
  if (!requireSavedDocument(doc, '插入交叉引用')) return;
  var target = 'latest';
  try {
    var asked = window.prompt('引用第几个编号公式？（数字，或 latest 表示最近一个）', 'latest');
    if (asked === null) return;
    asked = (asked || '').replace(/\s/g, '');
    if (/^\d+$/.test(asked) || asked.toLowerCase() === 'latest') target = asked;
  } catch (e) { /* keep the default */ }
  var para = caretParagraphIndex(app);
  if (!para) {
    alert('无法定位插入点，请将光标放在正文段落中再试。');
    return;
  }
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e0b) {
    alert('读取文档失败：' + (e0b && e0b.message ? e0b.message : e0b));
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert('无法关闭文档，交叉引用未插入。请关闭文档后重试。');
    return;
  }
  bridgeXhr('POST', '/crossref?to=' + encodeURIComponent(target) + '&at=' + para,
    binaryStringToBytes(data),
    { contentType: 'application/octet-stream', timeout: 60000 },
    function (err, response) {
      inserting = false;
      if (err) {
        var failure = bridgeFailureMessage(err);
        if (err.status === 400 && /numbered equation/.test(err.body || '')) {
          failure = '文档里没有可用于交叉引用的编号公式。\n\n' + failure;
        }
        var reopened = reopenDocument(app, fullPath);
        if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
        alert(failure);
        return;
      }
      var answer;
      try {
        answer = JSON.parse(response.responseText);
      } catch (e2) {
        var reopenedParse = reopenDocument(app, fullPath);
        alert('交叉引用返回了无法解析的结果：' + (e2 && e2.message ? e2.message : e2) +
          (reopenedParse ? '' : '\n\n' + closedDocumentMessage(fullPath)));
        return;
      }
      if (typeof answer.docx !== 'string') {
        var reopenedShape = reopenDocument(app, fullPath);
        alert('交叉引用返回了意外的结果形态。' +
          (reopenedShape ? '' : '\n\n' + closedDocumentMessage(fullPath)));
        return;
      }
      try {
        writeBinaryFile(fullPath, base64ToBinary(answer.docx));
      } catch (e3) {
        var reopenedWrite = reopenDocument(app, fullPath);
        var writeFailure = '写回文档失败：' + (e3 && e3.message ? e3.message : e3);
        if (!reopenedWrite) writeFailure += '\n\n' + closedDocumentMessage(fullPath);
        alert(writeFailure);
        return;
      }
      var reopenedAfterWrite = reopenDocument(app, fullPath);
      var bookmark = answer.bookmark || '';
      var message = '交叉引用已插入' + (bookmark ? '（' + bookmark + '）' : '');
      if (!reopenedAfterWrite) {
        alert(message + '。' + closedDocumentMessage(fullPath));
        return;
      }
      console.log('[MathTypeRs] ' + message);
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

// How often a running edit session asks the bridge whether the editor saved.
var SESSION_POLL_MS = 400;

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

// The 1-based ordinals of the equation objects the selection range covers,
// counting only the objects the bridge's default ProgID filter counts. Unlike
// selectedEquationOrdinal this reports every object the range touches, and a
// collapsed caret at an object edge does not count.
function selectedEquationOrdinals(app) {
  var none = { ordinals: [], count: 0 };
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return none;
  var start = null;
  var end = null;
  try {
    start = app.Selection.Range.Start;
    end = app.Selection.Range.End;
  } catch (e) { return none; }
  if (typeof start !== 'number' || typeof end !== 'number') return none;
  var ordinals = [];
  var count = 0;
  var ordinal = 0;
  for (var i = 1; i <= doc.InlineShapes.Count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e2) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    count++;
    var shapeStart = null;
    var shapeEnd = null;
    try {
      shapeStart = shape.Range.Start;
      shapeEnd = shape.Range.End;
    } catch (e3) { continue; }
    if (typeof shapeStart !== 'number' || typeof shapeEnd !== 'number') continue;
    if (shapeStart < end && shapeEnd > start) ordinals.push(ordinal);
  }
  return { ordinals: ordinals, count: count };
}

// Select the index-th equation object among the editable ones, so the document shows
// which object the editor is working on. Returns false when the host cannot select.
function selectEquationObject(app, index) {
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return false;
  var ordinal = 0;
  for (var i = 1; i <= doc.InlineShapes.Count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    if (ordinal !== index) continue;
    try { shape.Range.Select(); return true; } catch (e2) { /* older host */ }
    try { shape.Select(); return true; } catch (e3) { /* no selection API */ }
    return false;
  }
  return false;
}

// Mark the object being edited. Selecting it is the marker; a status-bar hint stands
// in when the host cannot select an inline shape.
function markEquationEdit(app, index) {
  if (selectEquationObject(app, index)) return;
  try { app.StatusBar = '正在编辑第 ' + index + ' 个公式'; } catch (e) { /* not exposed */ }
}

function clearEquationMark(app) {
  try { app.StatusBar = ''; } catch (e) { /* not exposed */ }
}

// The document stayed open during the session, so the user may have typed into it,
// saved it, or both. Ask before a write-back replaces those edits.
function confirmReplacingEdits() {
  var commit = false;
  try {
    commit = wps.confirm('文档里有编辑公式期间产生的修改，或会话开始前就没保存的修改。\n写回编辑结果会丢弃它们并重新打开，继续吗？');
  } catch (e) { commit = true; }
  return commit;
}

// Whether the document holds edits this session did not make: saved ones show up as
// different bytes on disk, unsaved ones as the dirty flag. Pre-existing unsaved state
// was confirmed before the session started and compatibility mode keeps the flag set
// after a reopen, so only a dirty flag that appeared during the session is new evidence.
function documentChangedSince(session, current) {
  var onDisk = null;
  try { onDisk = hostApp().FileSystem.readAsBinaryString(session.fullPath); } catch (e) { onDisk = null; }
  if (onDisk !== session.baseline) return true;
  var unsavedNow = false;
  try { unsavedNow = current.Saved === false; } catch (e2) { unsavedNow = false; }
  return unsavedNow && !session.dirtyAtStart;
}

function sameDocumentAsSession(app, session) {
  var current = null;
  try { current = app.ActiveDocument; } catch (e) { current = null; }
  var samePath = false;
  try { samePath = !!current && sameDocumentPath(current.FullName, session.fullPath); } catch (e2) { samePath = false; }
  return samePath ? current : null;
}

// Hand the object's equation to the editor through the bridge. WPS holds the open
// file locked on Windows, so the bridge edits a copy in the temp directory and the
// document stays open for the whole session. Each save made in the editor is written
// back while the session runs, and only that write-back closes the document; it is
// reopened at once and the edited object is selected again, like the insert path.
function activateEquationObject(app, index) {
  if (activating) return;
  if (inserting) { alert('插入公式或编号复位正在进行，请完成后再编辑公式。'); return; }
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert('请先保存文档，再编辑公式对象。');
    return;
  }
  // Never call doc.Save() here: WPS's own writer re-serialises the whole document
  // (and that is what scrambles MathType documents). Unsaved text cannot survive the
  // first write-back, so it is confirmed once here. The insert path instead requires
  // a save before it starts. Compatibility mode reports an unmodified document as
  // unsaved too, so this prompt can appear there as well. Later write-backs only ask
  // about edits made during the session.
  var unsaved = false;
  try { unsaved = doc.Saved === false; } catch (e0) { unsaved = false; }
  if (unsaved) {
    var go = false;
    try {
      go = wps.confirm('WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n编辑公式会在写回时改用磁盘上的版本并重新打开，未保存的修改会丢弃。继续吗？');
    } catch (e1) { go = true; }
    if (!go) return;
  }
  // The bridge edits a copy of the file on disk; every write-back asks before dropping
  // anything WPS gained after this point.
  var copyPath = bridgeStagingPath('.docx');
  var session = {
    token: 'mathtype-rs-' + new Date().getTime(),
    copyPath: copyPath,
    fullPath: doc.FullName,
    index: index,
    // The document's bytes as of the last write this session made: the baseline for
    // telling this session's own writes from edits made in WPS while it ran.
    baseline: null,
    // Highest save revision the poll has written back.
    written: 0,
    // Highest save revision seen, written back once the current write finishes.
    pending: 0,
    busy: false,
    // Set when a write-back must not happen again: the user kept their edits, the
    // document was switched, or the document could not take the write. The copy stays.
    stopped: false,
    active: true,
    timer: null,
    pollMisses: 0,
    // Whether WPS already marked the document unsaved when the session started. That
    // state was confirmed before the copy was made.
    dirtyAtStart: unsaved
  };
  try {
    session.baseline = hostApp().FileSystem.readAsBinaryString(session.fullPath);
    writeBinaryFile(copyPath, session.baseline);
  } catch (e2) {
    alert('无法创建文档副本，公式未进入编辑：' + copyPath);
    return;
  }
  activating = true;
  markEquationEdit(app, index);
  bridgeRegister(copyPath, function (registerErr) {
    if (registerErr) {
      session.active = false;
      activating = false;
      clearEquationMark(app);
      alert('公式未进入编辑：' + bridgeFailureMessage(registerErr) +
        '\n副本保留在：' + copyPath);
      return;
    }
    var query = '/activate?index=' + index +
      '&path=' + encodeURIComponent(copyPath) +
      '&out=' + encodeURIComponent(copyPath) +
      '&token=' + encodeURIComponent(session.token);
    bridgeXhr('POST', query, '',
      // The request lives as long as the editing session.
      { contentType: 'text/plain; charset=utf-8', timeout: 3600000 },
      function (err, response) {
        session.active = false;
        stopSessionPolling(session);
        finishActivation(app, session, err, response);
      });
    pollSession(session);
  });
}

// Ask the bridge whether the editor saved. A save reaches the document as soon as
// the poll sees it, without waiting for the session to end.
function pollSession(session) {
  if (!session.active) return;
  session.timer = setTimeout(function () {
    if (!session.active) return;
    bridgeGet('/session?token=' + encodeURIComponent(session.token), function (err, text) {
      if (!session.active) return;
      if (err) {
        // A bridge that went away fails the /activate request too; stop asking.
        if (err.unreachable) return;
        // The first poll can overtake the request that registers the session, and a
        // bridge that does not publish sessions answers 404 forever. Give the former
        // a few seconds, then stop for good.
        var retries = err.status === 404 ? 25 : (err.status >= 500 ? 5 : 0);
        if (session.pollMisses < retries) {
          session.pollMisses += 1;
          pollSession(session);
        }
        return;
      }
      session.pollMisses = 0;
      var state = null;
      try { state = JSON.parse(text); } catch (e) { state = null; }
      if (state && state.revision > session.written) requestWriteBack(session, state.revision);
      pollSession(session);
    });
  }, SESSION_POLL_MS);
}

function stopSessionPolling(session) {
  if (session.timer) {
    clearTimeout(session.timer);
    session.timer = null;
  }
}

function requestWriteBack(session, revision) {
  if (revision > session.pending) session.pending = revision;
  pumpWriteBack(session);
}

// One write-back at a time: a save seen while the document is closed waits its turn.
function pumpWriteBack(session) {
  if (session.busy || session.stopped || session.pending <= session.written) return;
  session.busy = true;
  var revision = session.pending;
  bridgeGetBinary('/session/document?token=' + encodeURIComponent(session.token) +
    '&revision=' + revision, function (err, data) {
    if (err) {
      session.busy = false;
      // 409: a newer save replaced this one; the next poll brings its number.
      // Any other failure drops this fetch: the bridge writes the session's last
      // document to the copy at the end, so the final write-back still has it.
      if (err.status !== 409) session.pending = session.written;
      return;
    }
    writeBackDuringSession(session, data, function (written) {
      if (written) session.written = revision;
      session.busy = false;
      pumpWriteBack(session);
    });
  });
}

// Put one save into the open document. Only this closes the document: WPS keeps the
// file locked while it is open, so the bytes are written with the document closed and
// the document is reopened and the edited object selected again at once.
function writeBackDuringSession(session, data, done) {
  var app = hostApp();
  var current = sameDocumentAsSession(app, session);
  if (!current) {
    session.stopped = true;
    alert('文档已切换，编辑结果未写回。副本保留在：' + session.copyPath);
    done(false);
    return;
  }
  if (documentChangedSince(session, current) && !confirmReplacingEdits()) {
    session.stopped = true;
    alert('编辑结果未写回，文档保持打开。副本保留在：' + session.copyPath);
    done(false);
    return;
  }
  if (!closeDocumentForBridge(app, current)) {
    session.stopped = true;
    alert('无法关闭文档，编辑结果未写回。副本保留在：' + session.copyPath);
    done(false);
    return;
  }
  try {
    writeBinaryFile(session.fullPath, data);
  } catch (e) {
    var failure = '编辑结果无法写回：' + session.fullPath + '\n副本保留在：' + session.copyPath;
    if (!reopenDocument(app, session.fullPath)) failure += '\n\n' + closedDocumentMessage(session.fullPath);
    session.stopped = true;
    alert(failure);
    done(false);
    return;
  }
  session.baseline = data;
  if (!reopenDocument(app, session.fullPath)) {
    session.stopped = true;
    alert('公式已更新。' + closedDocumentMessage(session.fullPath) +
      '\n后续保存会写入副本：' + session.copyPath);
    done(true);
    return;
  }
  selectEquationObject(app, session.index);
  done(true);
}

// Wait for a write-back in flight, then settle the session.
function finishActivation(app, session, err, response) {
  if (session.busy) {
    setTimeout(function () { finishActivation(app, session, err, response); }, 50);
    return;
  }
  settleActivation(app, session, err, response);
}

function settleActivation(app, session, err, response) {
  var copyPath = session.copyPath;
  if (err) {
    // The editor may have saved after the last poll, and the bridge keeps a failed
    // session readable. Fetch its last revision and write that back before deciding
    // what to do with the copy.
    bridgeGet('/session?token=' + encodeURIComponent(session.token), function (statusErr, text) {
      var revision = null;
      if (!statusErr && text) {
        try {
          var state = JSON.parse(text);
          if (state && typeof state.revision === 'number') revision = state.revision;
        } catch (e) { revision = null; }
      }
      function finish(settled) {
        activating = false;
        clearEquationMark(app);
        if (!settled) {
          alert(bridgeFailureMessage(err) + '\n\n副本保留在：' + copyPath);
          return;
        }
        removeTempFile(copyPath);
        alert(bridgeFailureMessage(err));
      }
      if (revision === null) {
        // Nothing says what the bridge published. A stopped session already named the
        // copy as its recovery path, so only a session that never stopped may drop it.
        finish(!session.stopped);
        return;
      }
      flushSavedRevision(session, revision, finish);
    });
    return;
  }
  var answer = null;
  try { answer = JSON.parse(response.responseText); } catch (e) { answer = null; }
  // A bridge that does not report revisions writes every save back only at the end.
  var revisioned = !!(answer && typeof answer.revision === 'number');
  var revision = revisioned ? answer.revision : 0;
  if (answer && answer.cancelled) {
    // The window closed without saving anything after the last Ctrl+S, but that
    // explicit save is what the user asked to keep. Stay busy until it is written.
    flushSavedRevision(session, revisioned ? revision : 0, function (settled) {
      activating = false;
      if (settled) removeTempFile(copyPath);
      clearEquationMark(app);
    });
    return;
  }
  activating = false;
  if (session.stopped) {
    // The user kept their edits, or the document could not take the write. Any save
    // the poll did not write is in the copy, which the alerts already named.
    if (revisioned && revision > session.written) {
      alert('会话结束时仍有未写回的保存，副本保留在：' + copyPath);
    }
    clearEquationMark(app);
    return;
  }
  if (revisioned && revision <= session.written) {
    // Every save, including the last one, already reached the document.
    removeTempFile(copyPath);
    clearEquationMark(app);
    return;
  }
  // The last save was made as the session ended and the poll did not fetch it: the
  // bridge wrote the finished document to the copy, so it is written back as before.
  var current = sameDocumentAsSession(app, session);
  if (!current) {
    alert('文档已切换，编辑结果未写回。副本保留在：' + copyPath);
    clearEquationMark(app);
    return;
  }
  if (documentChangedSince(session, current) && !confirmReplacingEdits()) {
    alert('编辑结果未写回，文档保持打开。副本保留在：' + copyPath);
    clearEquationMark(app);
    return;
  }
  var edited;
  try {
    edited = hostApp().FileSystem.readAsBinaryString(copyPath);
  } catch (e8) {
    alert('无法读取编辑后的副本，原文档未改动。副本保留在：' + copyPath);
    clearEquationMark(app);
    return;
  }
  if (!closeDocumentForBridge(app, current)) {
    alert('无法关闭文档，编辑结果未写回。副本保留在：' + copyPath);
    clearEquationMark(app);
    return;
  }
  try {
    writeBinaryFile(session.fullPath, edited);
  } catch (e9) {
    var failure = '编辑结果无法写回：' + session.fullPath + '\n副本保留在：' + copyPath;
    if (!reopenDocument(app, session.fullPath)) failure += '\n\n' + closedDocumentMessage(session.fullPath);
    alert(failure);
    clearEquationMark(app);
    return;
  }
  removeTempFile(copyPath);
  if (reopenDocument(app, session.fullPath)) {
    selectEquationObject(app, session.index);
  } else {
    alert('公式已更新。' + closedDocumentMessage(session.fullPath));
  }
  clearEquationMark(app);
}

// Write the newest save the poll did not fetch before the session ended. `done` is told
// whether the copy can be removed: only a session that wrote everything may drop it.
function flushSavedRevision(session, revision, done) {
  if (session.stopped) {
    done(false);
    return;
  }
  if (revision <= session.written || revision === 0) {
    done(true);
    return;
  }
  bridgeGetBinary('/session/document?token=' + encodeURIComponent(session.token) +
    '&revision=' + revision, function (err, data) {
    if (err) {
      alert('编辑器最后一次保存未能写回，副本保留在：' + session.copyPath +
        '\n\n' + bridgeFailureMessage(err));
      done(false);
      return;
    }
    writeBackDuringSession(session, data, function (written) { done(written); });
  });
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
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) { alert(bridgeFailureMessage(registerErr)); return; }
    bridgeXhr('POST',
      '/clipboard/write?path=' + encodeURIComponent(fullPath) + '&index=' + index, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 30000 },
      function (err, response) {
        if (err) { alert(bridgeFailureMessage(err)); return; }
        try {
          var answer = JSON.parse(response.responseText);
          console.log('[MathTypeRs] 已复制：' + answer.latex);
        } catch (e) { /* the receipt is informational */ }
      });
  });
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

// ---------------------------------------------------------------------------
// Conversion and document commands: they read the selection or the whole file,
// hand it to the bridge, and put the answer back. Every one of them reports the
// bridge's reason instead of failing silently.
// ---------------------------------------------------------------------------

// A bridge failure keeps its own message (unreachable or HTTP status); an error
// raised before the request is shown as it is.
function bridgeOrLocalMessage(error) {
  if (error && (error.unreachable || typeof error.status === 'number')) {
    return bridgeFailureMessage(error);
  }
  return error && error.message ? error.message : String(error);
}

// <document directory>/<document stem><suffix>, with the host's own separator.
function documentOutputPath(doc, suffix) {
  var dir = doc.Path;
  var sep = dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + sep + stripExtension(doc.Name) + suffix;
}

// The ordinal of the equation object the user has selected, or 0 when the
// selection is not an equation object. Unlike selectedEquationOrdinal there is
// no "only one object in the document" fallback: conversion commands act on the
// selection, not on an arbitrary object.
function selectedEquationForConversion(app) {
  var shape = null;
  try {
    if (app.Selection.InlineShapes && app.Selection.InlineShapes.Count > 0) {
      shape = app.Selection.InlineShapes.Item(1);
    }
  } catch (e) { shape = null; }
  if (!shape || !isOurEquationShape(shape)) return 0;
  return selectedEquationOrdinal(app);
}

// The LaTeX behind the selection: the selected equation object's stream when one
// is selected, the selected text otherwise. onDone(err, latex).
function selectionLatexSource(app, onDone) {
  var index = selectedEquationForConversion(app);
  if (index === 0) {
    onDone(null, selectionLatex());
    return;
  }
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName) {
    onDone(new Error('请先保存文档，再转换公式。'), null);
    return;
  }
  if (!confirmDiskVersion(doc, '转换公式')) {
    onDone({ cancelled: true }, null);
    return;
  }
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    onDone(new Error('读取文档失败：' + (e && e.message ? e.message : e)), null);
    return;
  }
  bridgePostDocument('/equation?index=' + index, data, false, function (err, text) {
    if (err) { onDone(err, null); return; }
    try {
      var answer = JSON.parse(text);
      onDone(null, answer.latex || '');
    } catch (e) {
      onDone(new Error('转换服务返回了无法解析的结果：' + (e && e.message ? e.message : e)), null);
    }
  });
}

// A ribbon command that reads the document must not run while an insert or an
// editing session owns it: the file on disk is then mid-change or unlocked only
// for the bridge. Silent for an insert in flight, explained for an editor session.
function busyWithDocument(action) {
  if (inserting) return true;
  if (activating) {
    alert('公式正在编辑器中编辑，请保存或取消后再' + action + '。');
    return true;
  }
  return false;
}

// Ribbon entry: replace the selection with the LaTeX of the selected equation.
// The selection's LaTeX, normalised by the bridge, replaces the selection: an
// equation object becomes its LaTeX source. `done` runs afterwards.
function equationToLatex(app, done) {
  // Keep the selection's Range: the bridge round trips take time, and the user
  // may move the caret before the answer arrives.
  var target = null;
  try { target = app.Selection.Range; } catch (e) { target = null; }
  selectionLatexSource(app, function (err, latex) {
    if (err) { if (!err.cancelled) alert(bridgeOrLocalMessage(err)); done(false); return; }
    if (isBlank(latex)) {
      alert('请先选中一个公式对象或 LaTeX 文本，再执行“转为 LaTeX”。');
      done(false);
      return;
    }
    bridgePostText('from=latex&to=latex', latex, function (err2, canonical) {
      if (err2) { alert(bridgeFailureMessage(err2)); done(false); return; }
      try {
        if (target && typeof target.Text === 'string') target.Text = canonical;
        else app.Selection.Text = canonical;
        done(true);
      } catch (e) {
        alert('替换文本失败：' + (e && e.message ? e.message : e));
        done(false);
      }
    });
  });
}

function OnEquationToLatex(control) {
  if (busyWithDocument('转换公式')) return;
  equationToLatex(hostApp(), function () {});
}

// The selected LaTeX text becomes an Office native equation: the bridge puts
// the equation on the system clipboard in every format (OMML first), and the
// host's own paste replaces the selection with it. That is the same route the
// Word add-in takes, so the two hosts paste the same bytes. A selection that
// already holds an equation is refused, as on the Word side.
function latexToEquation(app, done) {
  if (selectedEquationForConversion(app) !== 0) {
    alert('选区已经是公式，不需要转换。');
    done(false);
    return;
  }
  var latex = selectionLatex();
  if (isBlank(latex)) {
    alert('请先选中 LaTeX 文本，再执行“转为公式”。');
    done(false);
    return;
  }
  bridgeXhr('POST', '/clipboard/write', latex,
    { contentType: 'text/plain; charset=utf-8', timeout: 30000 },
    function (err) {
      if (err) { alert(bridgeFailureMessage(err)); done(false); return; }
      try {
        app.Selection.Paste();
        done(true);
      } catch (e) {
        alert('粘贴公式失败：' + (e && e.message ? e.message : e));
        done(false);
      }
    });
}

function OnLatexToEquation(control) {
  if (busyWithDocument('转换公式')) return;
  latexToEquation(hostApp(), function () {});
}

// Ribbon entry: TeX toggle. An equation becomes LaTeX, LaTeX becomes an
// equation; anything else is reported.
function OnToggleTex(control) {
  if (busyWithDocument('切换公式')) return;
  var app = hostApp();
  if (selectedEquationForConversion(app) !== 0) {
    equationToLatex(app, function () {});
    return;
  }
  if (isBlank(selectionLatex())) {
    alert('请先选中一个公式对象或 LaTeX 文本，再执行“智能切换”。');
    return;
  }
  latexToEquation(app, function () {});
}

// Ribbon entry: render the selected equation and save the PNG next to the document.
function OnExportPng(control) {
  if (busyWithDocument('导出 PNG')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.Path || !doc.Name) {
    alert('请先保存文档，再执行“导出 PNG”。');
    return;
  }
  selectionLatexSource(app, function (err, latex) {
    if (err) { if (!err.cancelled) alert(bridgeOrLocalMessage(err)); return; }
    if (isBlank(latex)) {
      alert('请先选中一个公式对象或 LaTeX 文本，再执行“导出 PNG”。');
      return;
    }
    var outPath = documentOutputPath(doc, '.png');
    bridgePostBinary('from=latex&to=png', latex, function (err2, data) {
      if (err2) { alert(bridgeFailureMessage(err2)); return; }
      try {
        writeBinaryFile(outPath, data);
      } catch (e) {
        alert('写入 PNG 失败：' + (e && e.message ? e.message : e) + '\n路径：' + outPath);
        return;
      }
      alert('已导出：' + outPath);
    });
  });
}

// Standard base64 back to a one-character-per-byte binary string.
function base64ToBinary(text) {
  var alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  var out = [];
  var buffer = 0;
  var bits = 0;
  for (var i = 0; i < text.length; i++) {
    var ch = text.charAt(i);
    if (ch === '=') break;
    var value = alphabet.indexOf(ch);
    if (value < 0) continue;
    buffer = (buffer << 6) | value;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      out.push(String.fromCharCode((buffer >> bits) & 0xff));
    }
  }
  return out.join('');
}

// The host reads a file as one character per byte; XHR must send the bytes as a
// typed array, or the browser would UTF-8 encode everything above 0x7f.
function binaryStringToBytes(text) {
  var bytes = new Uint8Array(text.length);
  for (var i = 0; i < text.length; i++) {
    bytes[i] = text.charCodeAt(i) & 0xff;
  }
  return bytes;
}

function readDocumentBytes(app, doc) {
  return app.FileSystem.readAsBinaryString(doc.FullName);
}

// POST one document as raw bytes. `binary` selects the one-char-per-byte
// response the HTML page needs; JSON answers come back as ordinary text.
function bridgePostDocument(path, data, binary, onDone) {
  bridgeXhr('POST', path, binaryStringToBytes(data),
    { contentType: 'application/octet-stream', binary: binary },
    function (err, response) {
      onDone(err || null, response ? response.responseText : null);
    });
}

// WPS marks documents as unsaved in compatibility mode. Any command that reads
// the file from disk works on that version, so say so before going ahead.
function confirmDiskVersion(doc, action) {
  var unsaved = true;
  try { unsaved = doc.Saved === false; } catch (e) { unsaved = false; }
  if (!unsaved) return true;
  try {
    return wps.confirm('WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n' +
      action + '将以磁盘上的版本为准，未保存的修改不会出现在结果里。继续吗？');
  } catch (e2) {
    return true;
  }
}

// The failure lines of a document-level report, each prefixed with its ordinal
// and position. `limit` cuts the list short; without it every failure is
// listed. An empty list gives the empty string.
function formatFailureLines(failures, limit) {
  var count = limit === undefined ? failures.length : Math.min(limit, failures.length);
  var lines = '';
  for (var i = 0; i < count; i++) {
    lines += '\n  #' + failures[i].index + ' ' + failures[i].location + '：' + failures[i].error;
  }
  return lines;
}

// Ask for one of `choices`; null means the user cancelled. A host without prompt,
// or an answer outside the list, keeps the fallback.
function promptChoice(question, fallback, choices) {
  try {
    var asked = window.prompt(question, fallback);
    if (asked === null) return null;
    asked = (asked || '').replace(/\s/g, '').toLowerCase();
    return choices.indexOf(asked) >= 0 ? asked : fallback;
  } catch (e) {
    return fallback;
  }
}

// Ribbon entry: number every equation of the document into a separate copy.
function OnNumberEquations(control) {
  if (busyWithDocument('设置公式编号')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert('请先保存文档，再执行“公式编号设置”。');
    return;
  }
  var style = promptChoice(
    '编号格式：plain（纯序号）/ chapter（章.序号）/ section（章.节.序号）/ paragraph（按标题重排）',
    'plain',
    ['plain', 'chapter', 'section', 'paragraph']
  );
  if (style === null) return;
  if (!confirmDiskVersion(doc, '公式编号设置')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert('读取文档失败：' + (e && e.message ? e.message : e));
    return;
  }
  var outPath = documentOutputPath(doc, '-numbered.docx');
  bridgePostDocument('/number?style=' + style + '&side=right', data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert('编号返回了无法解析的结果：' + (e && e.message ? e.message : e));
      return;
    }
    if (typeof answer.docx !== 'string') {
      alert('编号返回了意外的结果形态。');
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert('写入编号后的文档失败：' + (e && e.message ? e.message : e) + '\n路径：' + outPath);
      return;
    }
    alert('已为 ' + (answer.count || 0) + ' 个公式编号（' + style + ' 格式）。\n' +
      '已另存为：' + outPath + '\n' +
      '编号是 Word 域：在宿主里全选后按 F9 更新域即可重排。');
  });
}

// Ribbon entry: set the preferences of the selected equations, or of every
// equation, from a style preset, the formula on the clipboard, or the editor's
// new-equation preferences. The result is a separate copy; the original stays
// as it is. Selection ordinals use the bridge's ProgID-filtered object order,
// the same order /equation uses.
function OnFormatEquations(control) {
  if (busyWithDocument('格式化公式')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert('请先保存文档，再执行“格式化公式”。');
    return;
  }
  var scope = promptChoice(
    '范围：selection（选中的公式）/ document（全文档）',
    'document',
    ['selection', 'document']
  );
  if (scope === null) return;
  var ordinals = [];
  var inlineCount = 0;
  if (scope === 'selection') {
    var selection = selectedEquationOrdinals(app);
    ordinals = selection.ordinals;
    inlineCount = selection.count;
    if (ordinals.length === 0) {
      alert('选区里没有公式对象。请先选中公式，或改用全文档。');
      return;
    }
  }
  var source = promptChoice(
    '基准：preset（样式预设）/ clipboard（剪贴板里的公式）/ new-equation（新公式偏好）',
    'preset',
    ['preset', 'clipboard', 'new-equation']
  );
  if (source === null) return;
  var query;
  if (source === 'preset') {
    var preset = promptChoice(
      '样式预设：default / classic / compact / large-print',
      'default',
      ['default', 'classic', 'compact', 'large-print']
    );
    if (preset === null) return;
    query = 'preset=' + preset;
  } else {
    query = 'from=' + source;
  }
  if (scope === 'selection') {
    query += '&only=' + ordinals.join(',') + '&count=' + inlineCount +
      '&progid=' + encodeURIComponent('MathTypeRs,Equation.DSMT4');
  }
  if (!confirmDiskVersion(doc, '格式化公式')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert('读取文档失败：' + (e && e.message ? e.message : e));
    return;
  }
  var outPath = documentOutputPath(doc, '-formatted.docx');
  bridgePostDocument('/format-equations?' + query, data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert('格式化公式返回了无法解析的结果：' + (e && e.message ? e.message : e));
      return;
    }
    var report = answer.report || {};
    var failures = report.failures || [];
    var skipped = answer.skipped || 0;
    var skippedNote = skipped ? '，跳过 ' + skipped + ' 个没有公式流的对象' : '';
    if (typeof answer.docx !== 'string') {
      var headline = (report.total || 0) === 0
        ? '没有找到可格式化的公式对象' +
          (skipped ? '（跳过 ' + skipped + ' 个没有公式流的对象）' : '') + '，未写出文档。'
        : '没有可写出的公式对象，全部 ' + report.total + ' 个失败。';
      alert(headline + formatFailureLines(failures));
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert('写入格式化后的文档失败：' + (e && e.message ? e.message : e) + '\n路径：' + outPath);
      return;
    }
    var reopened = reopenDocument(app, outPath);
    var scopeLabel = scope === 'selection' ? '选中的 ' + ordinals.length + ' 个公式' : '全文档';
    var sourceLabel = source === 'preset' ? '样式预设' :
      source === 'clipboard' ? '剪贴板公式' : '新公式偏好';
    var summary = '格式化公式完成（' + scopeLabel + '，基准：' + sourceLabel + '）：共 ' +
      (report.total || 0) + ' 个，成功 ' + (report.succeeded || 0) + '，失败 ' +
      failures.length + skippedNote + '。\n' +
      '已另存为：' + outPath + formatFailureLines(failures) +
      (reopened ? '\n副本已在新窗口打开。' : '\n无法自动打开副本，请手动打开：' + outPath) +
      '\n原文档未被修改。';
    alert(summary);
  });
}

// Ribbon entry: convert every equation of the document into a separate copy.
function OnBatchConvert(control) {
  if (busyWithDocument('批量转换')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert('请先保存文档，再执行“批量转换”。');
    return;
  }
  var format = promptChoice(
    '目标格式：latex / mathml / omath / png',
    'omath',
    ['latex', 'mathml', 'omath', 'png']
  );
  if (format === null) return;
  if (!confirmDiskVersion(doc, '批量转换')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert('读取文档失败：' + (e && e.message ? e.message : e));
    return;
  }
  var outPath = documentOutputPath(doc, '-converted.docx');
  bridgePostDocument('/batch?to=' + format + '&mode=replace', data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert('批量转换返回了无法解析的结果：' + (e && e.message ? e.message : e));
      return;
    }
    var report = answer.report || {};
    if (report.mode !== 'replace' || typeof answer.docx !== 'string') {
      alert('批量转换返回了意外的结果形态。');
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert('写入转换后的文档失败：' + (e && e.message ? e.message : e) + '\n路径：' + outPath);
      return;
    }
    var failures = report.failures || [];
    var summary = '批量转换完成：共 ' + (report.total || 0) + ' 个，成功 ' +
      (report.succeeded || 0) + '，失败 ' + failures.length + '。\n' +
      '已另存为：' + outPath + formatFailureLines(failures, 5);
    if (failures.length > 5) summary += '\n  …（其余见转换服务日志）';
    summary += '\n注意：整篇文档级转换。原文档未被修改。';
    alert(summary);
  });
}

// Ribbon entry: export the whole document as one self-contained web page.
function OnExportHtml(control) {
  if (busyWithDocument('导出网页')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert('请先保存文档，再执行“导出网页”。');
    return;
  }
  if (!confirmDiskVersion(doc, '导出网页')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert('读取文档失败：' + (e && e.message ? e.message : e));
    return;
  }
  var outPath = documentOutputPath(doc, '.html');
  bridgePostDocument('/export-html', data, true, function (err, html) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    try {
      writeBinaryFile(outPath, html);
    } catch (e) {
      alert('写入网页失败：' + (e && e.message ? e.message : e) + '\n路径：' + outPath);
      return;
    }
    alert('已导出：' + outPath);
  });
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
