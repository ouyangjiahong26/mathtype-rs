// Behaviour checks for main.js that need no WPS: the host is a stub, the bridge
// is a scripted XMLHttpRequest. Run with `node --test apps/wps-addin/main.test.js`.

const assert = require('node:assert');
const child_process = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, 'main.js'), 'utf8');
const ribbon = fs.readFileSync(path.join(__dirname, 'ribbon.zh-CN.xml'), 'utf8');
const ribbonEn = fs.readFileSync(path.join(__dirname, 'ribbon.en-US.xml'), 'utf8');

// The language dictionaries main.js carries; the ribbon labels must match them.
const languageContext = {};
vm.runInNewContext(source, languageContext);
const zhMessages = languageContext.MESSAGES['zh-CN'];
const enMessages = languageContext.MESSAGES['en-US'];

function xmlAttributes(markup) {
  const attrs = {};
  const pattern = /([\w:-]+)="([^"]*)"/g;
  let match;
  while ((match = pattern.exec(markup))) attrs[match[1]] = match[2];
  return attrs;
}

function ribbonGroups(markup) {
  const groups = [];
  const groupPattern = /<group\b([^>]*)>([\s\S]*?)<\/group>/g;
  let group;
  while ((group = groupPattern.exec(markup))) {
    const buttons = [];
    const buttonPattern = /<button\b([^>]*?)\/>/g;
    let button;
    while ((button = buttonPattern.exec(group[2]))) buttons.push(xmlAttributes(button[1]));
    groups.push({ attrs: xmlAttributes(group[1]), buttons });
  }
  return groups;
}

// The bridge's route table is the contract the add-in posts to: a path missing
// there is answered 404, and the ribbon command fails at runtime. The bridge
// prints the table itself: `--print-routes` reads the same table the server
// dispatches on, so the test runs the built binary instead of parsing Rust source.
function bridgeRoutePaths() {
  const root = path.join(__dirname, '..', '..');
  const binary = path.join(
    root,
    'target',
    'debug',
    process.platform === 'win32' ? 'mathtype-rs.exe' : 'mathtype-rs'
  );
  if (!fs.existsSync(binary)) {
    child_process.execFileSync('cargo', ['build', '-p', 'mathtype-rs'], {
      cwd: root,
      stdio: 'inherit',
    });
  }
  const routes = JSON.parse(
    child_process.execFileSync(binary, ['--print-routes'], { encoding: 'utf8' })
  );
  return routes.map((route) => route.path);
}

// A host whose document records whether it was closed when the bridge request
// was sent, so the test can tell "close before write" from "write while open".
// Its text is one string whose paragraphs end in \r the way WPS reports them, so
// inserting a one-paragraph snippet splits a paragraph and leaves the following
// text in the next one exactly as the desktop host does.
function makeHost() {
  const state = {
    closed: false,
    reopened: 0,
    alerts: [],
    confirmed: 0,
    objectizeSawClosed: null,
    activateSawClosed: null,
    activateUrl: null,
    activatePath: null,
    requests: [],
    sent: [],
    bodies: [],
    text: '\r',
    files: { 'C:\\docs\\locked.docx': 'ORIGINAL' },
    writes: [],
    removed: [],
    inserted: [],
    fieldsUpdated: 0,
    targetedFieldUpdates: 0,
    insertFails: false,
    fieldsUpdateFails: false,
    targetedFieldsUpdateFails: false,
    selectionStart: 0,
    selectionEnd: 0,
    selectionText: 'x',
    bookmarks: new Map(),
    rangeDeletes: [],
    markDeletes: [],
    paragraphFormat: { Alignment: 0, LeftIndent: 0 },
    paragraphFormatRestored: [],
    beforeParagraphItem: null,
    writeFails: null,
    selected: 0,
  };
  const equationShape = {
    OLEFormat: { ProgID: 'Equation.DSMT4' },
    Range: {
      Start: 5,
      Select() {
        state.selected += 1;
      },
    },
  };
  function paragraphRanges() {
    const ranges = [];
    let start = 0;
    for (let i = 0; i < state.text.length; i++) {
      if (state.text.charAt(i) === '\r') {
        ranges.push({ start, end: i + 1 });
        start = i + 1;
      }
    }
    if (ranges.length === 0) ranges.push({ start: 0, end: state.text.length });
    return ranges;
  }
  function paragraphContaining(position) {
    const ranges = paragraphRanges();
    const clamped = Math.max(0, Math.min(position, Math.max(0, state.text.length - 1)));
    for (const range of ranges) {
      if (range.start <= clamped && clamped < range.end) return range;
    }
    return ranges[ranges.length - 1];
  }
  function editText(start, end, replacement) {
    const from = Math.max(0, Math.min(start, state.text.length));
    const to = Math.max(from, Math.min(end, state.text.length));
    const delta = replacement.length - (to - from);
    state.text = state.text.slice(0, from) + replacement + state.text.slice(to);
    const map = (position) => {
      if (position <= from) return position;
      if (position >= to) return position + delta;
      return from;
    };
    for (const [name, bookmark] of Array.from(state.bookmarks.entries())) {
      if (bookmark.Start === bookmark.End) continue;
      const mappedStart = map(bookmark.Start);
      const mappedEnd = map(bookmark.End);
      if (mappedEnd <= mappedStart) state.bookmarks.delete(name);
      else {
        bookmark.Start = mappedStart;
        bookmark.End = mappedEnd;
      }
    }
    const clamp = (position) => Math.max(0, Math.min(position, state.text.length));
    state.selectionStart = clamp(state.selectionStart);
    state.selectionEnd = clamp(state.selectionEnd);
  }
  function makeRange(start, end) {
    const from = typeof start === 'number' ? start : 0;
    const to = typeof end === 'number' ? end : from;
    return {
      Start: from,
      End: to,
      get Text() {
        return state.text.slice(from, to);
      },
      set Text(value) {
        editText(from, to, String(value));
      },
      Select() {
        state.selectionStart = from;
        state.selectionEnd = to;
      },
      Delete() {
        if (state.text.slice(from, to).indexOf('\r') >= 0) {
          state.markDeletes.push({ start: from, end: to });
        }
        editText(from, to, '');
      },
      InsertAfter(value) {
        editText(to, to, String(value));
      },
      InsertParagraphAfter() {
        editText(to, to, '\r');
      },
      get ParagraphFormat() {
        const source = state.paragraphFormat;
        const format = {
          Alignment: source.Alignment,
          LeftIndent: source.LeftIndent,
        };
        Object.defineProperty(format, 'Duplicate', {
          get() {
            return { Alignment: format.Alignment, LeftIndent: format.LeftIndent };
          },
        });
        return format;
      },
      set ParagraphFormat(value) {
        state.paragraphFormatRestored.push({ start: from, end: to, format: value });
        if (value) {
          state.paragraphFormat = {
            Alignment: value.Alignment,
            LeftIndent: value.LeftIndent,
          };
        }
      },
    };
  }
  function makeParagraph(entry) {
    return { Range: makeRange(entry.start, entry.end) };
  }
  const doc = {
    FullName: 'C:\\docs\\locked.docx',
    Name: 'locked.docx',
    Path: 'C:\\docs',
    Saved: true,
    Paragraphs: {
      get Count() {
        return paragraphRanges().length;
      },
      Item(index) {
        if (typeof state.beforeParagraphItem === 'function') state.beforeParagraphItem(index);
        const entry = paragraphRanges()[index - 1];
        if (!entry) throw new Error('no such paragraph');
        return makeParagraph(entry);
      },
    },
    InlineShapes: {
      Count: 1,
      Item() {
        return equationShape;
      },
    },
    Fields: {
      Update() {
        state.fieldsUpdated += 1;
        if (state.fieldsUpdateFails) throw new Error('field update refused');
      },
    },
    Range(start, end) {
      return makeRange(start, end);
    },
    Bookmarks: {
      Add(name, range) {
        state.bookmarks.set(name, { Start: range.Start, End: range.End });
      },
      Exists(name) {
        return state.bookmarks.has(name);
      },
      Item(name) {
        const bookmark = state.bookmarks.get(name);
        if (!bookmark) throw new Error('no such bookmark: ' + name);
        return {
          Range: {
            Start: bookmark.Start,
            End: bookmark.End,
            Fields: {
              Update() {
                if (state.targetedFieldsUpdateFails || state.fieldsUpdateFails) {
                  throw new Error('targeted field update refused');
                }
                state.targetedFieldUpdates += 1;
              },
            },
            Delete() {
              state.rangeDeletes.push({ start: bookmark.Start, end: bookmark.End });
              state.bookmarks.delete(name);
              editText(bookmark.Start, bookmark.End, '');
              state.selectionStart = bookmark.Start;
              state.selectionEnd = bookmark.Start;
            },
          },
          Delete() {
            state.bookmarks.delete(name);
          },
        };
      },
    },
    Close() {
      state.closed = true;
    },
  };
  const app = {
    DisplayAlerts: 1,
    ActiveDocument: doc,
    Env: {
      GetTempPath() {
        return 'C:\\temp\\';
      },
      GetAppDataPath() {
        return 'C:\\Users\\me\\AppData\\Roaming';
      },
    },
    FileSystem: {
      readAsBinaryString(path) {
        if (!(path in state.files)) throw new Error('no such file: ' + path);
        return state.files[path];
      },
      readAsString(path) {
        if (!(path in state.files)) throw new Error('no such file: ' + path);
        return state.files[path];
      },
      writeAsBinaryString(path, data) {
        if (state.writeFails === path) throw new Error('cannot write ' + path);
        state.writes.push({ path, data, closed: state.closed });
        state.files[path] = data;
      },
      Remove(path) {
        state.removed.push(path);
        delete state.files[path];
      },
    },
    Selection: {
      get Text() {
        if (state.selectionEnd > state.selectionStart) {
          return state.text.slice(state.selectionStart, state.selectionEnd);
        }
        return state.selectionText;
      },
      set Text(value) {
        state.selectionText = String(value);
      },
      Range: { Text: 'x' },
      get Start() {
        return state.selectionStart;
      },
      get End() {
        return state.selectionEnd;
      },
      Paragraphs: {
        Item() {
          return makeParagraph(paragraphContaining(state.selectionStart));
        },
      },
      InlineShapes: {
        Count: 1,
        Item() {
          return equationShape;
        },
      },
      InsertFile(path) {
        if (state.insertFails) throw new Error('import refused');
        const data = state.files[path];
        const start = state.selectionStart;
        const end = state.selectionEnd;
        // A one-paragraph snippet arrives as its equation object followed by the
        // snippet's paragraph mark, so the rest of the paragraph moves after it.
        editText(start, end, '\u0001\r');
        const after = start + 2;
        state.selectionStart = after;
        state.selectionEnd = after;
        state.inserted.push({ path, data, closed: state.closed, start, end: after });
      },
    },
    Documents: {
      Open(opened) {
        state.reopened += 1;
        state.openedPath = opened;
        state.closed = false;
      },
    },
  };
  const wps = {
    confirm() {
      state.confirmed += 1;
      return true;
    },
    ApiEvent: { AddApiEventListener() {} },
  };
  return { state, app, wps };
}

function load(host, respond, sourceOverride) {
  // Requests a test holds open: a live edit session needs /activate pending while the
  // poll and the write-back happen.
  const pending = [];
  function deliver(xhr, answer) {
    if (answer.network) {
      // A network failure fires readystatechange with status 0 before `error`.
      xhr.status = 0;
      xhr.responseText = '';
      xhr.readyState = 4;
      xhr.onreadystatechange();
      if (xhr.onerror) xhr.onerror();
      return;
    }
    xhr.status = answer.status;
    xhr.responseText = answer.body;
    xhr.readyState = 4;
    xhr.onreadystatechange();
  }
  const context = {
    window: {
      Application: host.app,
      location: { href: 'http://127.0.0.1:3890/MathTypeRs_1.4.1/index.html' },
    },
    wps: host.wps,
    Application: host.app,
    // The source copy reads the host's UI language; zh keeps the Chinese texts the
    // assertions below match against. Language tests override this field.
    navigator: { language: 'zh-CN' },
    console: { log() {}, error() {} },
    alert(message) {
      host.state.alerts.push(message);
    },
    setTimeout: (fn, ms) => setTimeout(fn, ms),
    clearTimeout: (id) => clearTimeout(id),
    XMLHttpRequest: class {
      constructor() {
        this.headers = {};
      }
      open(method, url) {
        this.method = method;
        this.url = url;
      }
      setRequestHeader(name, value) {
        this.headers[name] = value;
      }
      overrideMimeType() {}
      send(body) {
        host.state.bodies.push(body);
        host.state.sent.push({
          method: this.method,
          url: this.url,
          headers: this.headers,
          body,
        });
        const answer = respond(this.url, this);
        if (answer && answer.defer) {
          pending.push({ url: this.url, xhr: this });
          return;
        }
        setImmediate(() => deliver(this, answer));
      }
    },
  };
  vm.runInNewContext(sourceOverride || source, context);
  // Answer every open request whose URL contains `pattern`.
  context.__release = (pattern, answer) => {
    for (let i = pending.length - 1; i >= 0; i--) {
      if (pending[i].url.indexOf(pattern) < 0) continue;
      const xhr = pending.splice(i, 1)[0].xhr;
      setImmediate(() => deliver(xhr, answer));
    }
  };
  return context;
}

// Adds the WPS web dialog host surface to a stub: PluginStorage plus
// CreateWebDialog. onShow runs once the command makes the dialog visible, the
// way the dialog page would answer the request. Each record lets a test answer
// or close the dialog later.
function withWebDialog(host, options) {
  const settings = options || {};
  const items = new Map();
  const records = [];
  host.wps.PluginStorage = {
    getItem(key) {
      return items.has(key) ? items.get(key) : null;
    },
    setItem(key, value) {
      items.set(key, String(value));
    },
    removeItem(key) {
      items.delete(key);
    },
  };
  host.wps.CreateWebDialog = function (url, title, width, height) {
    const match = /[?&]key=([^&]+)/.exec(url);
    const token = match ? decodeURIComponent(match[1]) : '';
    const record = {
      url,
      title,
      width,
      height,
      visible: false,
      deleted: false,
      request: null,
      requestKey: 'mathTypeRsDialogRequest.' + token,
      resultKey: 'mathTypeRsDialogResult.' + token,
      answer(values) {
        items.set(this.resultKey, JSON.stringify({ values }));
        this.visible = false;
      },
      cancel() {
        items.set(this.resultKey, JSON.stringify({ cancelled: true }));
        this.visible = false;
      },
      close() {
        this.visible = false;
      },
    };
    const dialog = {
      IsModal: false,
      Delete: () => {
        record.deleted = true;
      },
    };
    Object.defineProperty(dialog, 'Visible', {
      get() {
        return record.visible;
      },
      set(value) {
        record.visible = value;
        if (value) {
          record.request = JSON.parse(items.get(record.requestKey) || 'null');
          if (settings.onShow) settings.onShow(record);
        }
      },
    });
    record.dialog = dialog;
    records.push(record);
    return dialog;
  };
  host.state.dialogs = records;
  host.state.dialogStorage = items;
  return records;
}

function insertResponder(host, options) {
  const settings = options || {};
  return (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) {
      if (settings.composeNetwork) return { network: true };
      const latex = settings.latex === undefined ? 'x+1' : settings.latex;
      return { status: 200, body: JSON.stringify({ latex }) };
    }
    if (url.indexOf('/snippet') >= 0) {
      if (settings.snippetStatus) return { status: settings.snippetStatus, body: 'refused' };
      return { status: 200, body: settings.snippet || 'SNIPPET' };
    }
    return { status: 200, body: '{"ok":true}' };
  };
}

const OBJECT = String.fromCharCode(1);

// The paragraph texts as WPS reports them: one entry per paragraph mark, with
// an inserted equation standing in as its object character.
function paragraphTexts(host) {
  const parts = host.state.text.split('\r');
  parts.pop();
  return parts;
}

function placeCaret(host, before, after) {
  host.state.text = before + after + '\r';
  host.state.selectionStart = before.length;
  host.state.selectionEnd = before.length;
  host.state.selectionText = '';
}

function selectPlainLatex(host, before, latex, after) {
  host.state.text = before + latex + after + '\r';
  host.state.selectionStart = before.length;
  host.state.selectionEnd = before.length + latex.length;
  host.app.Selection.InlineShapes = {
    Count: 0,
    Item() {
      return null;
    },
  };
}

function selectEquationObject(host) {
  host.state.text = 'A' + OBJECT + 'B\r';
  host.state.selectionStart = 1;
  host.state.selectionEnd = 2;
  host.state.selectionText = '';
}

function liveSaveResponder(host, savedText) {
  return (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: savedText };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision: 1, active: true, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  };
}

test('inserts through a snippet while the document stays open and unsaved', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.closed, false, 'the document is never closed');
  assert.strictEqual(host.state.reopened, 0, 'the document is never reopened');
  assert.strictEqual(host.state.inserted.length, 1, 'the snippet is imported');
  assert.strictEqual(host.state.inserted[0].data, 'SNIPPET');
  assert.strictEqual(host.state.inserted[0].closed, false);
  assert.strictEqual(host.state.fieldsUpdated, 0);
  assert.deepStrictEqual(host.state.alerts, []);
  assert.ok(
    host.state.requests.some((url) => /\/snippet\?latex=x%2B1&form=inline/.test(url)),
    'the inline snippet is requested'
  );
  assert.ok(
    !host.state.requests.some((url) => url.indexOf('/objectize') >= 0),
    'the file-level insert is gone'
  );
  assert.strictEqual(host.state.removed.length, 1, 'the temp snippet is removed');
});

test('sends the display form to the snippet endpoint', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('display');
  await flush();

  assert.strictEqual(host.state.inserted.length, 1);
  assert.ok(host.state.requests.some((url) => /form=display/.test(url)));
  assert.strictEqual(host.state.closed, false);
});

test('gives a numbered snippet a fresh bookmark and updates fields', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('numbered-right');
  await flush();

  assert.strictEqual(host.state.inserted.length, 1);
  const request = host.state.requests.find((url) => url.indexOf('/snippet') >= 0);
  assert.match(request, /form=numbered-right/);
  assert.match(request, /&bookmark=ZEqnNum\d{6}&/);
  assert.match(request, /&id=\d+/);
  assert.match(request, /&path=C%3A%5Cdocs%5Clocked.docx/);
  assert.match(request, /&para=1/);
  assert.strictEqual(host.state.targetedFieldUpdates, 1, 'the new bookmark range is updated');
  assert.strictEqual(host.state.fieldsUpdated, 0, 'the whole document is not updated');
  assert.strictEqual(host.state.closed, false);
});

test('the snippet and compose requests carry the discovered port and token', async () => {
  const host = makeHost();
  host.state.files[DISCOVERY_PATH] = discoveryFile(43210, 'secret-token');
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  const compose = host.state.sent.find((request) => request.url.indexOf('/compose') >= 0);
  const snippet = host.state.sent.find((request) => request.url.indexOf('/snippet') >= 0);
  assert.ok(compose, 'the editor is opened');
  assert.ok(snippet, 'the snippet is requested');
  assert.ok(compose.url.startsWith('http://127.0.0.1:43210/'), compose.url);
  assert.ok(snippet.url.startsWith('http://127.0.0.1:43210/'), snippet.url);
  assert.strictEqual(compose.headers.Authorization, 'Bearer secret-token');
  assert.strictEqual(snippet.headers.Authorization, 'Bearer secret-token');
});

test('falls back to the whole document when the bookmark range cannot update fields', async () => {
  const host = makeHost();
  host.state.targetedFieldsUpdateFails = true;
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('numbered-left');
  await flush();

  assert.strictEqual(host.state.inserted.length, 1);
  assert.strictEqual(host.state.targetedFieldUpdates, 0);
  assert.strictEqual(host.state.fieldsUpdated, 1);
});

test('imports into an unsaved document that has no path', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Path = '';
  host.app.ActiveDocument.FullName = '文档1';
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.inserted.length, 1);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('registers a saved document before the first snippet save', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  const register = host.state.requests.findIndex(
    (url) => String(url).indexOf('/document/register') >= 0
  );
  const snippet = host.state.requests.findIndex(
    (url) => String(url).indexOf('/snippet') >= 0
  );
  assert.ok(register >= 0, 'the document is registered');
  assert.ok(snippet > register, 'registration precedes the snippet request');
});

test('refuses a binary wps document before opening the editor', async () => {
  const host = makeHost();
  host.app.ActiveDocument.FullName = 'C:\\docs\\notes.wps';
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.requests.length, 0);
  assert.strictEqual(host.state.inserted.length, 0);
  assert.match(host.state.alerts[0], /\.docx/);
});

test('a cancelled session inserts nothing', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, { latex: '' }));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.inserted.length, 0);
  assert.ok(!host.state.requests.some((url) => url.indexOf('/snippet') >= 0));
  assert.deepStrictEqual(host.state.alerts, []);
});

test('a refused snippet keeps the composed LaTeX', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, { snippetStatus: 500 }));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.inserted.length, 0);
  assert.strictEqual(host.state.closed, false);
  assert.match(host.state.alerts[0], /公式未插入/);
  assert.match(host.state.alerts[0], /mathtype-rs-\d+\.tex/);
});

test('an import failure keeps the composed LaTeX and removes the snippet', async () => {
  const host = makeHost();
  host.state.insertFails = true;
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.inserted.length, 0);
  assert.strictEqual(host.state.closed, false);
  assert.match(host.state.alerts[0], /无法插入公式/);
  assert.match(host.state.alerts[0], /mathtype-rs-\d+\.tex/);
  assert.strictEqual(host.state.removed.length, 1, 'the snippet is removed in finally');
});

test('an unreachable bridge is reported before any snippet request', async () => {
  const host = makeHost();
  const context = load(host, insertResponder(host, { composeNetwork: true }));
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.inserted.length, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.ok(!host.state.requests.some((url) => url.indexOf('/snippet') >= 0));
});

test('a field update refusal still leaves the imported equation', async () => {
  const host = makeHost();
  host.state.fieldsUpdateFails = true;
  const context = load(host, insertResponder(host, {}));
  context.insertEquationObject('numbered-left');
  await flush();

  assert.strictEqual(host.state.inserted.length, 1);
  assert.deepStrictEqual(host.state.alerts, []);
  assert.strictEqual(host.state.closed, false);
});

test('seeds every insert form with the selected LaTeX text', async () => {
  for (const form of ['inline', 'display', 'numbered-right', 'numbered-left']) {
    const host = makeHost();
    selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
    const context = load(host, insertResponder(host, { latex: '\\sqrt{x}' }));
    context.insertEquationObject(form);
    await flush();

    const compose = host.state.requests.find((url) => url.indexOf('/compose') >= 0);
    assert.ok(compose, form + ' opens the editor');
    assert.ok(
      compose.indexOf('seed=' + encodeURIComponent('\\sqrt{x}')) >= 0,
      form + ' passes the selected LaTeX as the seed'
    );
    if (form === 'inline') {
      assert.deepStrictEqual(
        paragraphTexts(host),
        ['A' + OBJECT + 'B'],
        'inline replaces the selection inside its paragraph'
      );
    } else {
      assert.deepStrictEqual(
        paragraphTexts(host),
        ['A\\sqrt{x}B', OBJECT],
        form + ' keeps the original paragraph and adds the equation after it'
      );
    }
  }
});

test('omits a selection too long to carry in the compose request line', async () => {
  const host = makeHost();
  const long = 'a'.repeat(9000);
  selectPlainLatex(host, 'A', long, 'B');
  const context = load(host, insertResponder(host, { latex: 'x+1' }));
  context.insertEquationObject('display');
  await flush();

  const compose = host.state.requests.find((url) => url.indexOf('/compose') >= 0);
  assert.ok(compose, 'the editor still opens');
  assert.ok(compose.indexOf('seed=') < 0, 'the oversized seed is left out');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('an inline insert replaces a selected equation object without seeding from it', async () => {
  const host = makeHost();
  selectEquationObject(host);
  const context = load(host, insertResponder(host, { latex: 'x+1' }));
  context.insertEquationObject('inline');
  await flush();

  const compose = host.state.requests.find((url) => url.indexOf('/compose') >= 0);
  assert.ok(compose, 'the editor opens');
  assert.ok(compose.indexOf('seed=') < 0, 'the selected object is not a seed');
  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 1);
  assert.strictEqual(host.state.bookmarks.size, 0, 'the committed insert removes its anchor');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('a cancelled inline session keeps a selected equation object', async () => {
  const host = makeHost();
  selectEquationObject(host);
  const context = load(host, liveSaveResponder(host, 'x+1'));
  context.insertEquationObject('inline');
  await sleep(320);
  context.__release('/compose', {
    status: 200,
    body: '{"latex":"","cancelled":true,"revision":1}',
  });
  await sleep(140);

  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.state.bookmarks.size, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('an empty result after a live save keeps a selected equation object', async () => {
  const host = makeHost();
  selectEquationObject(host);
  const context = load(host, liveSaveResponder(host, 'x+1'));
  context.insertEquationObject('inline');
  await sleep(320);
  context.__release('/compose', { status: 400, body: '编辑器没有产出公式' });
  await sleep(140);

  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.state.bookmarks.size, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('a blank live save keeps a selected equation object until a later save', async () => {
  const host = makeHost();
  selectEquationObject(host);
  let revision = 0;
  let active = true;
  let text = '';
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: text };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision, active, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('inline');
  revision = 1;
  text = 'x+1';
  await sleep(320);
  revision = 2;
  text = '';
  await sleep(320);
  assert.deepStrictEqual(
    paragraphTexts(host),
    ['A' + OBJECT + 'B'],
    'the blank save restored the original object'
  );
  assert.strictEqual(host.state.bookmarks.size, 0);
  revision = 3;
  text = 'x+2';
  await sleep(320);
  active = false;
  context.__release('/compose', { status: 200, body: '{"latex":"x+2","revision":3}' });
  await sleep(140);

  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.state.inserted.length, 2, 'the later save replaced the object again');
  assert.strictEqual(host.state.bookmarks.size, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('an import failure keeps a selected equation object in place', async () => {
  const host = makeHost();
  selectEquationObject(host);
  host.state.insertFails = true;
  const context = load(host, insertResponder(host, { latex: '\\sqrt{x}' }));
  context.insertEquationObject('inline');
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.state.bookmarks.size, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法插入公式/);
});

test('a final import failure after a live save replaces the selected equation object', async () => {
  const host = makeHost();
  selectEquationObject(host);
  let revision = 0;
  let active = true;
  let text = '';
  let snippetFails = false;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: text };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision, active, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) {
      if (snippetFails) return { status: 500, body: 'refused' };
      return { status: 200, body: 'SNIPPET' };
    }
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('inline');
  revision = 1;
  text = 'x+1';
  await sleep(320);
  assert.deepStrictEqual(
    paragraphTexts(host),
    ['A' + OBJECT + OBJECT + 'B'],
    'the live save keeps the selected object while the editor is open'
  );
  snippetFails = true;
  active = false;
  context.__release('/compose', { status: 200, body: '{"latex":"x+2","revision":2}' });
  await sleep(160);

  assert.deepStrictEqual(
    paragraphTexts(host),
    ['A' + OBJECT + 'B'],
    'the live-saved equation stays and the selected object is removed'
  );
  assert.strictEqual(host.state.bookmarks.size, 0, 'the anchor bookmark is gone');
  assert.strictEqual(host.state.inserted.length, 1, 'only the live save imported');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /公式未插入/);
});

test('restores the inline paragraph format after the host replaces the paragraph', async () => {
  const host = makeHost();
  host.state.paragraphFormat = { Alignment: 2, LeftIndent: 72 };
  selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
  const context = load(host, insertResponder(host, { latex: 'x+1' }));
  context.insertEquationObject('inline');
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A' + OBJECT + 'B']);
  assert.strictEqual(host.state.paragraphFormatRestored.length, 1);
  const restored = host.state.paragraphFormatRestored[0];
  assert.strictEqual(restored.format.Alignment, 2);
  assert.strictEqual(restored.format.LeftIndent, 72);
});

test('keeps an inline insert inside its paragraph at the middle and the end', async () => {
  const middle = makeHost();
  placeCaret(middle, 'AA', 'BB');
  const middleContext = load(middle, insertResponder(middle, { latex: 'x+1' }));
  middleContext.insertEquationObject('inline');
  await flush();
  assert.deepStrictEqual(paragraphTexts(middle), ['AA' + OBJECT + 'BB']);
  assert.strictEqual(middle.app.ActiveDocument.Paragraphs.Count, 1, 'the paragraph is not split');

  const end = makeHost();
  placeCaret(end, 'CCCC', '');
  const endContext = load(end, insertResponder(end, { latex: 'x+1' }));
  endContext.insertEquationObject('inline');
  await flush();
  assert.deepStrictEqual(paragraphTexts(end), ['CCCC' + OBJECT]);
  assert.strictEqual(end.app.ActiveDocument.Paragraphs.Count, 1, 'no empty paragraph follows');
});

test('places display and numbered equations in their own paragraph after the caret paragraph', async () => {
  for (const form of ['display', 'numbered-right', 'numbered-left']) {
    const host = makeHost();
    host.state.text = 'first\rsecond\rthird\r';
    host.state.selectionStart = 8;
    host.state.selectionEnd = 8;
    host.state.selectionText = '';
    const context = load(host, insertResponder(host, { latex: 'x+1' }));
    context.insertEquationObject(form);
    await flush();

    assert.deepStrictEqual(
      paragraphTexts(host),
      ['first', 'second', OBJECT, 'third'],
      form + ' leaves the original paragraphs untouched'
    );
    assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 4, form + ' adds one paragraph');
    const snippet = host.state.requests.find((url) => url.indexOf('/snippet') >= 0);
    assert.match(snippet, new RegExp('form=' + form));
    assert.match(snippet, /&para=2/);
    if (form === 'display') {
      assert.strictEqual(host.state.targetedFieldUpdates, 0, 'display has no numbering field');
    } else {
      assert.match(snippet, /&bookmark=ZEqnNum\d{6}&/);
      assert.strictEqual(host.state.targetedFieldUpdates, 1, 'the numbered bookmark is updated');
    }
  }
});

test('cancelling a live session restores the selected LaTeX and original paragraphs', async () => {
  for (const form of ['inline', 'display']) {
    const host = makeHost();
    selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
    const context = load(host, liveSaveResponder(host, 'x+1'));
    context.insertEquationObject(form);
    await sleep(320);
    const during = form === 'inline' ? ['A' + OBJECT + 'B'] : ['A\\sqrt{x}B', OBJECT];
    assert.deepStrictEqual(paragraphTexts(host), during, form + ' inserted during the session');
    context.__release('/compose', {
      status: 200,
      body: '{"latex":"","cancelled":true,"revision":1}',
    });
    await sleep(140);
    assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B'], form + ' restored the selection');
    assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 1);
    assert.strictEqual(host.state.bookmarks.size, 0);
  }
});

test('editor saves replace a display equation in the same paragraph', async () => {
  const host = makeHost();
  host.state.text = 'AB\r';
  host.state.selectionStart = 1;
  host.state.selectionEnd = 1;
  let revision = 0;
  let active = true;
  let text = '';
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: text };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision, active, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('display');
  revision = 1;
  text = 'x+1';
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['AB', OBJECT]);
  assert.strictEqual(host.state.bookmarks.size, 1, 'the display equation has a live anchor');
  revision = 2;
  text = 'x+2';
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['AB', OBJECT], 'still one equation paragraph');
  assert.strictEqual(host.state.inserted.length, 2, 'the second save replaced the first');
  assert.strictEqual(host.state.rangeDeletes.length, 1, 'the old anchor was deleted first');
  active = false;
  context.__release('/compose', { status: 200, body: '{"latex":"x+2","revision":2}' });
  await sleep(140);
  assert.strictEqual(host.state.inserted.length, 2, 'closing did not insert a third copy');
  assert.deepStrictEqual(paragraphTexts(host), ['AB', OBJECT]);
  assert.strictEqual(host.state.bookmarks.size, 0, 'the live anchor is gone');
});

test('an empty final result leaves the selected LaTeX and paragraphs unchanged', async () => {
  const host = makeHost();
  selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
  const context = load(host, insertResponder(host, { latex: '' }));
  context.insertEquationObject('display');
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B']);
  assert.ok(!host.state.requests.some((url) => url.indexOf('/snippet') >= 0));
  assert.deepStrictEqual(host.state.alerts, []);
});

test('a bridge empty-result rejection after a live save restores the document', async () => {
  for (const message of ['编辑器没有产出公式', 'The editor produced no equation']) {
    const host = makeHost();
    selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
    const context = load(host, liveSaveResponder(host, 'x+1'));
    context.insertEquationObject('display');
    await sleep(320);
    assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B', OBJECT]);
    context.__release('/compose', { status: 400, body: message });
    await sleep(140);
    assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B'], message + ' restores the original');
    assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 1);
    assert.deepStrictEqual(host.state.alerts, [], 'an empty editor is not reported as a failure');
    assert.strictEqual(host.state.bookmarks.size, 0);
  }
});

test('an empty-result rejection waits for an import that is still in flight', async () => {
  const host = makeHost();
  selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: 'x+1' };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision: 1, active: true, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { defer: true };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('display');
  await sleep(320);
  assert.ok(
    host.state.requests.some((url) => url.indexOf('/snippet') >= 0),
    'the live save is importing its snippet'
  );
  context.__release('/compose', { status: 400, body: '编辑器没有产出公式' });
  await sleep(80);
  context.__release('/snippet', { status: 200, body: 'SNIPPET' });
  await sleep(180);

  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B']);
  assert.strictEqual(host.state.inserted.length, 0, 'the aborted import writes nothing');
  assert.deepStrictEqual(host.state.alerts, []);
  assert.strictEqual(host.state.bookmarks.size, 0);
});

test('cancelling a display session between two paragraphs merges the empty paragraph back', async () => {
  const host = makeHost();
  host.state.text = 'first\rsecond\rthird\r';
  host.state.selectionStart = 8;
  host.state.selectionEnd = 8;
  host.state.selectionText = '';
  const context = load(host, liveSaveResponder(host, 'x+1'));
  context.insertEquationObject('display');
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['first', 'second', OBJECT, 'third']);
  context.__release('/compose', {
    status: 200,
    body: '{"latex":"","cancelled":true,"revision":1}',
  });
  await sleep(140);

  assert.deepStrictEqual(paragraphTexts(host), ['first', 'second', 'third']);
  assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 3);
  const removed = host.state.markDeletes[host.state.markDeletes.length - 1];
  assert.deepStrictEqual(
    removed,
    { start: 'first\rsecond'.length, end: 'first\rsecond'.length + 1 },
    'the empty paragraph merges into the paragraph before it'
  );
});

test('rolls back a created display paragraph when reading it fails', async () => {
  const host = makeHost();
  host.state.text = 'first\rsecond\rthird\r';
  host.state.selectionStart = 8;
  host.state.selectionEnd = 8;
  host.state.selectionText = '';
  const original = host.state.text;
  let threw = false;
  host.state.beforeParagraphItem = () => {
    if (!threw && host.state.text !== original) {
      threw = true;
      throw new Error('paragraph read refused');
    }
  };
  const context = load(host, insertResponder(host, { latex: 'x+1' }));
  context.insertEquationObject('display');
  await flush();

  assert.strictEqual(threw, true, 'the paragraph read failed after creating it');
  assert.deepStrictEqual(paragraphTexts(host), ['first', 'second', 'third']);
  assert.strictEqual(host.state.alerts.length, 1);
});

test('a blank live save removes the equation and a later save inserts it again', async () => {
  const host = makeHost();
  selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
  let revision = 0;
  let active = true;
  let text = '';
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: text };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision, active, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('display');
  revision = 1;
  text = 'x+1';
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B', OBJECT]);
  revision = 2;
  text = '';
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B'], 'the blank save restored the original');
  assert.strictEqual(host.state.bookmarks.size, 0);
  revision = 3;
  text = 'x+2';
  await sleep(320);
  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B', OBJECT], 'a later save inserts again');
  active = false;
  context.__release('/compose', { status: 200, body: '{"latex":"x+2","revision":3}' });
  await sleep(140);
  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B', OBJECT]);
});

test('an import failure after a seeded insert restores the selected LaTeX', async () => {
  const host = makeHost();
  selectPlainLatex(host, 'A', '\\sqrt{x}', 'B');
  host.state.insertFails = true;
  const context = load(host, insertResponder(host, { latex: '\\sqrt{x}' }));
  context.insertEquationObject('display');
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A\\sqrt{x}B']);
  assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法插入公式/);
});

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

test('writes each editor save into the document before the editor closes', async () => {
  const host = makeHost();
  let revision = 0;
  let active = true;
  let text = '';
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: text };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision, active, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('inline');
  revision = 1;
  text = 'x+1';
  await sleep(320);
  assert.strictEqual(host.state.inserted.length, 1, 'the first save is in the document');
  assert.strictEqual(host.state.bookmarks.size, 1, 'the equation has a live anchor');
  revision = 2;
  text = 'x+2';
  await sleep(320);
  assert.strictEqual(host.state.inserted.length, 2, 'the second save replaced it');
  assert.strictEqual(host.state.rangeDeletes.length, 1, 'the old anchor was deleted first');
  active = false;
  context.__release('/compose', { status: 200, body: '{"latex":"x+2","revision":2}' });
  await sleep(140);
  assert.strictEqual(host.state.inserted.length, 2, 'closing did not insert a third copy');
  assert.strictEqual(host.state.bookmarks.size, 0, 'the live anchor is gone');
});

test('removes the live equation when the editor is cancelled after a save', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/compose') >= 0) return { defer: true };
    if (url.indexOf('/session/document') >= 0) return { status: 200, body: 'x+1' };
    if (url.indexOf('/session?') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({ revision: 1, active: true, cancelled: false }),
      };
    }
    if (url.indexOf('/snippet') >= 0) return { status: 200, body: 'SNIPPET' };
    return { status: 200, body: '{"ok":true}' };
  });
  context.insertEquationObject('inline');
  await sleep(320);
  assert.strictEqual(host.state.inserted.length, 1);
  context.__release('/compose', {
    status: 200,
    body: '{"latex":"","cancelled":true,"revision":1}',
  });
  await sleep(140);
  assert.strictEqual(host.state.rangeDeletes.length, 1, 'the saved equation is removed');
  assert.strictEqual(host.state.bookmarks.size, 0);
});

function recordRequests(host) {
  return (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"index":1}' };
  };
}

// The document registration that precedes every file-level command is not the
// command itself; assertions about the command ignore it.
function commandRequests(host) {
  return host.state.requests.filter((url) => String(url).indexOf('/document/register') < 0);
}

test('writes a chapter break through the bridge after closing the document', async () => {
  const host = makeHost();
  let sawClosed = null;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    sawClosed = host.state.closed;
    return { status: 200, body: '{"ok":true,"index":6}' };
  });
  context.OnInsertChapterBreak({});
  await flush();

  assert.strictEqual(sawClosed, true, 'the document is closed while the bridge writes');
  assert.strictEqual(host.state.reopened, 1, 'the document is reopened');
  assert.strictEqual(commandRequests(host).length, 1);
  assert.match(
    commandRequests(host)[0],
    /\/break\?kind=chapter&para=1&path=C%3A%5Cdocs%5Clocked\.docx&out=C%3A%5Cdocs%5Clocked\.docx/
  );
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /下一章复位段已插入（第 6 个）。/);
});

test('sends the section kind for the section break', async () => {
  const host = makeHost();
  const context = load(host, recordRequests(host));
  context.OnInsertSectionBreak({});
  await flush();

  assert.strictEqual(commandRequests(host).length, 1);
  assert.match(commandRequests(host)[0], /\/break\?kind=section&/);
  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /下一节复位段已插入（第 1 个）。/);
});

test('reopens the document and reports a server error when the break write fails', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 500, body: 'cannot write: os error 32' };
  });
  context.OnInsertChapterBreak({});
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
  assert.match(host.state.alerts[0], /os error 32/);
});

test('reopens the document and reports an unreachable bridge', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { network: true };
  });
  context.OnInsertChapterBreak({});
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.match(host.state.alerts[0], /无法连接本地转换服务/);
});

test('asks to save before inserting a chapter break when the document is unsaved', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, recordRequests(host));
  context.OnInsertChapterBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
  assert.match(host.state.alerts[0], /保存/);
});

test('asks to save before modifying a break', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, recordRequests(host));
  context.modifyBreak();
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false);
  assert.match(host.state.alerts[0], /保存/);
});

test('asks to save before inserting a cross reference', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, recordRequests(host));
  context.OnCrossReference({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false);
  assert.match(host.state.alerts[0], /保存/);
});

test('does not call the bridge when the document cannot be closed', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Close = () => {
    throw new Error('cannot close');
  };
  const context = load(host, recordRequests(host));
  context.OnInsertChapterBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法关闭文档/);
});

test('reports an unlocatable caret without touching the document', async () => {
  const host = makeHost();
  host.app.Selection.Paragraphs.Item = () => ({ Range: {} });
  const context = load(host, recordRequests(host));
  context.OnInsertChapterBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法定位插入点/);
});

test('tells the user the break was written when the document cannot be reopened', async () => {
  const host = makeHost();
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const context = load(host, recordRequests(host));
  context.OnInsertChapterBreak({});
  await flush();

  assert.strictEqual(host.state.reopened, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /复位段已插入/);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.docx/);
  assert.doesNotMatch(host.state.alerts[0], /服务器错误/);
});

// The modify command rewrites the break before the caret at the file level, like
// the insert commands: it asks for the operation and the new value, then hands the
// file to the bridge and reopens the document.

test('rewrites the break before the caret through the bridge', async () => {
  const host = makeHost();
  let sawClosed = null;
  let asked = 0;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    sawClosed = host.state.closed;
    return { status: 200, body: '{"ok":true,"at":2,"chapter":5}' };
  });
  context.window.prompt = () => {
    asked += 1;
    return asked === 1 ? 'chapter' : '5';
  };
  context.OnModifyBreak({});
  await flush();

  assert.strictEqual(sawClosed, true, 'the document is closed while the bridge writes');
  assert.strictEqual(host.state.reopened, 1, 'the document is reopened');
  assert.strictEqual(commandRequests(host).length, 1);
  assert.match(
    commandRequests(host)[0],
    /\/modify-break\?para=1&chapter=5&path=C%3A%5Cdocs%5Clocked\.docx&out=C%3A%5Cdocs%5Clocked\.docx/
  );
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /断点已改为章号 5（第 2 个）/);
});

test('deletes the break before the caret through the bridge', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"at":1}' };
  });
  context.window.prompt = () => 'delete';
  context.OnModifyBreak({});
  await flush();

  assert.strictEqual(commandRequests(host).length, 1);
  assert.match(commandRequests(host)[0], /\/modify-break\?para=1&delete=1&/);
  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /章节断点已删除（第 1 个）/);
});

test('accepts the Chinese word for deleting a break', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"at":1}' };
  });
  context.window.prompt = () => '删除';
  context.OnModifyBreak({});
  await flush();

  assert.strictEqual(commandRequests(host).length, 1);
  assert.match(commandRequests(host)[0], /\/modify-break\?para=1&delete=1&/);
});

test('reports an unrecognised modify operation instead of assuming a chapter', async () => {
  const host = makeHost();
  const context = load(host, recordRequests(host));
  context.window.prompt = () => 'oops';
  context.OnModifyBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /chapter/);
});

test('keeps the document open when the modify prompt is cancelled', async () => {
  const host = makeHost();
  const context = load(host, recordRequests(host));
  context.window.prompt = () => null;
  context.OnModifyBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('rejects a new value that is not a positive whole number', async () => {
  const host = makeHost();
  let asked = 0;
  const context = load(host, recordRequests(host));
  context.window.prompt = () => {
    asked += 1;
    return asked === 1 ? 'section' : 'zero';
  };
  context.OnModifyBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, []);
  assert.strictEqual(host.state.closed, false);
  assert.match(host.state.alerts[0], /1 起的整数/);
});

test('reopens the document and reports a failed break write', async () => {
  const host = makeHost();
  let asked = 0;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 500, body: 'changing the break failed: no break' };
  });
  context.window.prompt = () => {
    asked += 1;
    return asked === 1 ? 'chapter' : '5';
  };
  context.OnModifyBreak({});
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
});

test('does not call the bridge when the document cannot be closed for a modify', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Close = () => {
    throw new Error('cannot close');
  };
  let asked = 0;
  const context = load(host, recordRequests(host));
  context.window.prompt = () => {
    asked += 1;
    return asked === 1 ? 'delete' : null;
  };
  context.OnModifyBreak({});
  await flush();

  assert.deepStrictEqual(host.state.requests, []);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法关闭文档/);
});

test('keeps the document open and silent when the compose session is cancelled', async () => {
  const host = makeHost();
  let objectized = 0;
  const context = load(host, (url) => {
    if (url.indexOf('/objectize') >= 0) {
      objectized += 1;
      return { status: 200, body: '{"ok":true}' };
    }
    return { status: 200, body: '{"latex":"","cancelled":true}' };
  });
  context.insertEquationObject('inline');
  await flush();

  assert.strictEqual(host.state.closed, false, 'the document is never closed');
  assert.strictEqual(objectized, 0, 'nothing is inserted');
  assert.deepStrictEqual(host.state.alerts, [], 'a cancellation is not an error');
});

// The activation path keeps the document open and lets the bridge edit a copy in
// the temp directory. The add-in writes the copy back only after the session ends.

function activateResponder(host, answer, onActivate) {
  return (url) => {
    if (url.indexOf('/activate') >= 0) {
      host.state.activateUrl = url;
      host.state.activateSawClosed = host.state.closed;
      host.state.selectedAtActivate = host.state.selected;
      host.state.activatePath = parameterFrom(url, 'path');
      if (onActivate) onActivate(host.state.activatePath);
      return answer;
    }
    return { status: 200, body: '{"ok":true}' };
  };
}

function parameterFrom(url, name) {
  const match = new RegExp('[?&]' + name + '=([^&]*)').exec(url);
  return match ? decodeURIComponent(match[1]) : null;
}

async function flush() {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));
}

// Writes the add-in made to the document itself, excluding the staged copy.
function originalWrites(host) {
  return host.state.writes.filter((write) => write.path === 'C:\\docs\\locked.docx');
}

test('edits a copy in the temp directory while the document stays open', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.copyAtActivate = host.state.files[copy];
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.activateSawClosed, false, 'the document is still open during /activate');
  assert.match(host.state.activatePath, /^C:\\temp\\mathtype-rs-\d+\.docx$/);
  assert.strictEqual(parameterFrom(host.state.activateUrl, 'out'), host.state.activatePath);
  assert.strictEqual(host.state.copyAtActivate, 'ORIGINAL', 'the copy holds the document');
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL', 'the original is untouched');
});

test('stages the copy in the directory named by the discovery file', async () => {
  const host = makeHost();
  host.state.files[DISCOVERY_PATH] = discoveryFile(43210, 'secret-token');
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.match(
    host.state.activatePath,
    /^C:\\temp\\mathtype-rs-bridge\\mathtype-rs-\d+\.docx$/
  );
  assert.strictEqual(
    parameterFrom(host.state.activateUrl, 'out'),
    host.state.activatePath
  );
});

test('writes the edited copy back to the original path and reopens it once', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'EDITED');
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.openedPath, 'C:\\docs\\locked.docx');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('leaves the original untouched and open when the editing session is cancelled', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"cancelled":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.closed, false, 'the document is never closed');
  assert.strictEqual(host.state.reopened, 0, 'the document is never reopened');
  assert.deepStrictEqual(originalWrites(host), [], 'nothing is written back');
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL');
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.deepStrictEqual(host.state.alerts, [], 'a cancellation is not an error');
});


test('explains a document without the equation object instead of repeating the bridge status', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, {
      status: 400,
      body: 'no equation object 1 with a MathTypeRs or Equation.DSMT4 ProgID',
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /没有可编辑的公式对象/);
  assert.match(host.state.alerts[0], /Save|保存/);
  assert.doesNotMatch(host.state.alerts[0], /HTTP/);
  assert.doesNotMatch(host.state.alerts[0], /ProgID/);
});

test('keeps the bridge status for a rejection that is not about a missing object', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 400, body: '?index= must give the 1-based number of the object' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /HTTP 400/);
  assert.match(host.state.alerts[0], /1-based/);
});

test('asks before replacing edits typed into the document during the session', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument.Saved = false;
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.confirmed, 1, 'the write-back asks once');
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.closed, false, 'the document stays open');
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.match(host.state.alerts[0], /编辑结果未写回/);
  assert.ok(host.state.alerts[0].includes(host.state.activatePath));
});

test('writes back when the user accepts losing edits typed during the session', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument.Saved = false;
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('asks before replacing edits saved into the document during the session', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.state.files['C:\\docs\\locked.docx'] = 'SAVED-EDIT';
      host.app.ActiveDocument.Saved = true;
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.confirmed, 1, 'the saved edit is not discarded silently');
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.closed, false);
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.match(host.state.alerts[0], /编辑结果未写回/);
});

test('writes back without asking when the document was not touched during the session', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.confirmed, 0, 'no prompt for an untouched document');
  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1);
});

test('refuses insert commands while an editing session is running', async () => {
  const host = makeHost();
  const urls = [];
  const answer = activateResponder(host, { status: 200, body: '{"ok":true}' });
  const context = load(host, (url) => {
    urls.push(url);
    return answer(url);
  });
  context.activateEquationObject(host.app, 1);
  context.insertEquationObject('inline');
  await flush();

  assert.ok(!urls.some((url) => url.indexOf('/objectize') >= 0), 'no insert request was sent');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /公式正在编辑器中编辑/);
});

test('refuses to start an edit while an insert command is running', async () => {
  const host = makeHost();
  const urls = [];
  const context = load(host, (url) => {
    urls.push(url);
    return { status: 200, body: '{"ok":true,"index":6}' };
  });
  context.OnInsertChapterBreak({});
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.ok(!urls.some((url) => url.indexOf('/activate') >= 0), 'no edit request was sent');
  assert.strictEqual(host.state.alerts.length, 2);
  assert.match(host.state.alerts[0], /插入公式或编号复位正在进行/);
  assert.match(host.state.alerts[1], /下一章复位段已插入/);
});

test('keeps the copy when another document is active at the write-back', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument = { FullName: 'C:\\docs\\other.docx' };
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.closed, false, 'the original is never closed');
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.match(host.state.alerts[0], /文档已切换/);
});

test('writes back when the host returns a new wrapper for the same document', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument = {
        FullName: 'C:\\docs\\locked.docx',
        Path: 'C:\\docs',
        Saved: false,
        Close() {
          host.state.closed = true;
        },
      };
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('writes back when the host reports the same path in another case', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument = {
        FullName: 'c:/DOCS/locked.docx',
        Path: 'C:\\docs',
        Saved: false,
        Close() {
          host.state.closed = true;
        },
      };
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('leaves the original untouched and open when the bridge rejects the edit', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 500, body: 'the editor exited with exit status: 1; nothing was changed' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.closed, false, 'the document is never closed');
  assert.strictEqual(host.state.reopened, 0);
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL');
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
  assert.match(host.state.alerts[0], /nothing was changed/);
});

test('leaves the original untouched and open when the bridge is unreachable', async () => {
  const host = makeHost();
  const context = load(host, activateResponder(host, { network: true }));
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.closed, false, 'the document is never closed');
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL');
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.match(host.state.alerts[0], /无法连接本地转换服务/);
  assert.match(host.state.alerts[0], /mathtype-rs --serve 0/);
});

test('does not call the bridge when the document copy cannot be made', async () => {
  const host = makeHost();
  host.app.FileSystem.readAsBinaryString = () => {
    throw new Error('denied');
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{"ok":true}' };
  });
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(requests, 0, 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法创建文档副本/);
});

test('keeps the edited copy and names it when the write-back fails', async () => {
  const host = makeHost();
  host.state.writeFails = 'C:\\docs\\locked.docx';
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL');
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.strictEqual(host.state.reopened, 1, 'the untouched original is reopened');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法写回/);
  assert.ok(host.state.alerts[0].includes(host.state.activatePath), 'the alert names the copy');
  assert.doesNotMatch(host.state.alerts[0], /服务器错误/);
});

test('keeps the copy and the document open when the write-back confirmation is declined', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
      host.app.ActiveDocument.Saved = false;
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.confirmed, 1, 'the write-back asks once');
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.match(host.state.alerts[0], /编辑结果未写回/);
});

test('keeps the edited copy and names it when the document cannot be closed for the write-back', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Close = () => {
    throw new Error('cannot close');
  };
  let requests = 0;
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true}' }, (copy) => {
      requests += 1;
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(requests, 1, 'the bridge edited the copy');
  assert.deepStrictEqual(originalWrites(host), []);
  assert.strictEqual(host.state.reopened, 0);
  assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'ORIGINAL');
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法关闭文档/);
  assert.ok(host.state.alerts[0].includes(host.state.activatePath), 'the alert names the copy');
});

test('tells the user the equation was saved when the document cannot be reopened after a success', async () => {
  const host = makeHost();
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const context = load(host, activateResponder(host, { status: 200, body: '{"ok":true}' }));
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.reopened, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /公式已更新/);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.docx/);
  assert.doesNotMatch(host.state.alerts[0], /服务器错误/);
});

// A bridge that keeps one edit session open while it publishes saves. The test calls
// `__release('/activate', ...)` when the session ends.
function liveSessionResponder(host, session) {
  return (url) => {
    if (url.indexOf('/activate') >= 0) {
      host.state.activateUrl = url;
      host.state.activateSawClosed = host.state.closed;
      host.state.selectedAtActivate = host.state.selected;
      host.state.activatePath = parameterFrom(url, 'path');
      host.state.activateToken = parameterFrom(url, 'token');
      return { defer: true };
    }
    if (url.indexOf('/session/document') >= 0) {
      const revision = Number(parameterFrom(url, 'revision'));
      if (session.conflicts && session.conflicts[revision]) {
        return { status: 409, body: 'that revision is no longer available' };
      }
      const body = session.documents[revision];
      if (body === undefined) {
        return { status: 409, body: 'that revision is no longer available' };
      }
      return { status: 200, body };
    }
    if (url.indexOf('/session') >= 0) {
      return {
        status: 200,
        body: JSON.stringify({
          revision: session.revision,
          active: true,
          cancelled: false,
          error: null,
        }),
      };
    }
    return { status: 200, body: '{"ok":true}' };
  };
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// Wait for a condition the polling code reaches after a chain of timers and requests.
async function waitFor(check, timeout = 2000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (check()) return true;
    await sleep(5);
  }
  return check();
}

test('selects the object when the edit starts', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true,"revision":1}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.ok(host.state.selectedAtActivate >= 1, 'the object is selected before the request');
  assert.ok(host.state.selected >= 2, 'the object is selected again after the write-back');
});

test('writes a save back while the editing session is still running', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const context = load(host, liveSessionResponder(host, session));
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the save never reached the document'
    );

    assert.deepStrictEqual(originalWrites(host), [
      { path: 'C:\\docs\\locked.docx', data: 'FIRST-SAVE', closed: true },
    ]);
    assert.strictEqual(host.state.reopened, 1, 'the document is reopened at once');
    assert.strictEqual(host.state.closed, false, 'the document is open again');
    assert.strictEqual(host.state.activateSawClosed, false, 'the request was sent with it open');
    assert.match(host.state.activateToken, /^mathtype-rs-\d+$/);
    assert.deepStrictEqual(host.state.alerts, []);
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":1}' });
    await flush();
  }

  assert.strictEqual(originalWrites(host).length, 1, 'the final revision is already written');
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('keeps polling when the first poll overtakes the session registration', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const answer = liveSessionResponder(host, session);
  let polls = 0;
  const context = load(host, (url) => {
    if (url.indexOf('/session?') >= 0) {
      polls += 1;
      if (polls === 1) return { status: 404, body: 'unknown session' };
    }
    return answer(url);
  });
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the save never reached the document after the first poll missed the session'
    );
    assert.ok(polls >= 2, 'the poll is retried');
    assert.deepStrictEqual(originalWrites(host).map((write) => write.data), ['FIRST-SAVE']);
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":1}' });
    await flush();
  }
});

test('writes each save back in order and keeps the latest', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const context = load(host, liveSessionResponder(host, session));
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(await waitFor(() => originalWrites(host).length >= 1), 'the first save was missed');
    session.revision = 2;
    session.documents[2] = 'SECOND-SAVE';
    assert.ok(await waitFor(() => originalWrites(host).length >= 2), 'the second save was missed');

    assert.deepStrictEqual(
      originalWrites(host).map((write) => write.data),
      ['FIRST-SAVE', 'SECOND-SAVE']
    );
    assert.strictEqual(host.state.files['C:\\docs\\locked.docx'], 'SECOND-SAVE');
    assert.deepStrictEqual(host.state.alerts, []);
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":2}' });
    await flush();
  }
});

test('keeps a save the editor made before closing without saving', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'SAVED' } };
  const context = load(host, liveSessionResponder(host, session));
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the save never reached the document'
    );
  } finally {
    context.__release('/activate', { status: 200, body: '{"cancelled":true,"revision":1}' });
    await flush();
    await sleep(10);
  }

  assert.deepStrictEqual(originalWrites(host).map((write) => write.data), ['SAVED']);
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.deepStrictEqual(host.state.alerts, [], 'an explicit save is not an error');
});

test('keeps the copy when a stopped session ends with an unreadable status', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const answer = liveSessionResponder(host, session);
  let statusFails = false;
  const context = load(host, (url) => {
    if (url.indexOf('/activate') >= 0) {
      host.state.activatePath = parameterFrom(url, 'path');
      return { defer: true };
    }
    if (statusFails && url.indexOf('/session') >= 0) {
      return { status: 500, body: 'the bridge restarted' };
    }
    return answer(url);
  });
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(
      await waitFor(() => host.state.alerts.length >= 1),
      'the reopen failure was never reported'
    );
    statusFails = true;
  } finally {
    context.__release('/activate', {
      status: 500,
      body: 'the editor exited with exit status: 1; nothing was changed',
    });
    await flush();
  }
  assert.ok(
    await waitFor(() => host.state.alerts.length >= 2),
    'the failed session was never reported'
  );
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.ok(
    host.state.alerts[1].includes(host.state.activatePath),
    'the error names the copy it keeps'
  );
});

test('writes the newer revision when the fetched one was replaced', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = {
    revision: 1,
    documents: { 1: 'FIRST-SAVE', 2: 'SECOND-SAVE' },
    conflicts: { 1: true },
  };
  let fetches = 0;
  const answer = liveSessionResponder(host, session);
  const context = load(host, (url) => {
    if (url.indexOf('/session/document') >= 0) fetches += 1;
    return answer(url);
  });
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(await waitFor(() => fetches >= 1), 'the first revision was fetched');
    session.revision = 2;
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the newer save was never written'
    );
    assert.deepStrictEqual(originalWrites(host).map((write) => write.data), ['SECOND-SAVE']);
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":2}' });
    await flush();
  }
});

test('writes the last published save when the session ends with an error', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'SAVED' } };
  const answer = liveSessionResponder(host, session);
  const context = load(host, (url) => {
    if (url.indexOf('/activate') >= 0) {
      host.state.activatePath = parameterFrom(url, 'path');
      return { status: 500, body: 'the editor exited with exit status: 1; nothing was changed' };
    }
    return answer(url);
  });
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.ok(
    await waitFor(() => originalWrites(host).length >= 1),
    'the published save never reached the document'
  );
  assert.deepStrictEqual(originalWrites(host).map((write) => write.data), ['SAVED']);
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
});

test('writes the last save at the end when the poll did not fetch it', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(
    host,
    activateResponder(host, { status: 200, body: '{"ok":true,"revision":1}' }, (copy) => {
      host.state.files[copy] = 'EDITED';
    })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1);
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
});

test('stops writing when the document cannot be reopened for a save', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const context = load(host, liveSessionResponder(host, session));
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the save never reached the file'
    );
    assert.strictEqual(host.state.reopened, 0);
    assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
    assert.strictEqual(host.state.alerts.length, 1);
    assert.match(host.state.alerts[0], /公式已更新/);
    assert.match(host.state.alerts[0], /C:\\docs\\locked\.docx/);
    assert.ok(host.state.alerts[0].includes(host.state.activatePath), 'the alert names the copy');

    session.revision = 2;
    session.documents[2] = 'SECOND-SAVE';
    await sleep(80);
    assert.strictEqual(originalWrites(host).length, 1, 'no further write without a document');
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":2}' });
    await flush();
    await sleep(10);
  }
  assert.strictEqual(host.state.alerts.length, 2, 'the end names the unwritten save');
  assert.match(host.state.alerts[1], /未写回的保存/);
  assert.ok(host.state.alerts[1].includes(host.state.activatePath), 'the copy is named again');
});

test('writes the last save from the copy when a live fetch fails', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const answer = liveSessionResponder(host, session);
  const context = load(host, (url) => {
    if (url.indexOf('/session/document') >= 0) {
      return { status: 500, body: 'cannot serve that save' };
    }
    return answer(url);
  });
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  await sleep(20);
  // The bridge still writes the finished document to the copy the add-in names.
  host.state.files[host.state.activatePath] = 'EDITED';

  context.__release('/activate', { status: 200, body: '{"ok":true,"revision":1}' });
  await flush();
  assert.ok(
    await waitFor(() => originalWrites(host).length >= 1),
    'the copy was never written back after the fetch failed'
  );

  assert.deepStrictEqual(originalWrites(host), [
    { path: 'C:\\docs\\locked.docx', data: 'EDITED', closed: true },
  ]);
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('keeps the copy when the last save cannot be fetched after a cancel', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const answer = liveSessionResponder(host, session);
  const context = load(host, (url) => {
    if (url.indexOf('/session/document') >= 0) {
      return { status: 500, body: 'cannot serve that save' };
    }
    return answer(url);
  });
  context.activateEquationObject(host.app, 1);
  await flush();

  // No poll ran before the session ended, so the explicit save is flushed at the end.
  context.__release('/activate', { status: 200, body: '{"cancelled":true,"revision":1}' });
  await flush();
  await sleep(10);

  assert.deepStrictEqual(originalWrites(host), []);
  assert.ok(!host.state.removed.includes(host.state.activatePath), 'the copy is kept');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /未能写回/);
  assert.ok(host.state.alerts[0].includes(host.state.activatePath), 'the alert names the copy');
});

test('asks once when the document was already unsaved, then saves without asking again', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const session = { revision: 1, documents: { 1: 'FIRST-SAVE' } };
  const context = load(host, liveSessionResponder(host, session));
  context.SESSION_POLL_MS = 1;
  context.activateEquationObject(host.app, 1);
  await flush();
  try {
    assert.strictEqual(host.state.confirmed, 1, 'the unsaved state is confirmed at the start');
    assert.ok(
      await waitFor(() => originalWrites(host).length >= 1),
      'the save never reached the document'
    );
    assert.strictEqual(host.state.confirmed, 1, 'compatibility mode does not ask on every save');
  } finally {
    context.__release('/activate', { status: 200, body: '{"ok":true,"revision":1}' });
    await flush();
  }
  assert.deepStrictEqual(host.state.alerts, []);
});

test('does not start the edit when the unsaved-changes confirmation is declined', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{"ok":true}' };
  });
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(requests, 0, 'no bridge request was sent');
  assert.strictEqual(host.state.selected, 0, 'the session never started');
  assert.strictEqual(host.state.closed, false);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('starts the edit only after the double-click event has returned', async () => {
  const host = makeHost();
  const listeners = {};
  host.wps.ApiEvent.AddApiEventListener = (name, handler) => {
    listeners[name] = handler;
  };
  const context = load(host, activateResponder(host, { status: 200, body: '{"ok":true}' }));
  context.registerActivationEvents();
  listeners.WindowBeforeDoubleClick();

  assert.strictEqual(host.state.closed, false, 'the document is still open inside the event handler');

  await new Promise((resolve) => setTimeout(resolve, 0));
  await flush();

  assert.strictEqual(host.state.activateSawClosed, false, 'the document stays open through the edit');
  assert.strictEqual(host.state.reopened, 1);
  assert.ok(host.state.removed.includes(host.state.activatePath), 'the copy is removed');
});

// The six conversion and document commands were dropped when insertion moved to
// equation objects. These checks pin them to the bridge contracts they now use.

function conversionResponder(host, latex) {
  return (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/equation') >= 0) {
      return { status: 200, body: JSON.stringify({ latex }) };
    }
    if (url.indexOf('to=png') >= 0) {
      return { status: 200, body: 'PNGDATA' };
    }
    return { status: 200, body: latex };
  };
}

test('turns the selected equation object into LaTeX in the selection', async () => {
  const host = makeHost();
  const context = load(host, conversionResponder(host, '\\frac{a+b}{c}'));
  context.OnEquationToLatex({});
  await flush();

  assert.match(host.state.requests[0], /\/equation\?index=1$/);
  assert.ok(ArrayBuffer.isView(host.state.bodies[0]), 'the document is uploaded as bytes');
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.match(host.state.requests[1], /\/convert\?from=latex&to=latex/);
  assert.strictEqual(host.app.Selection.Range.Text, '\\frac{a+b}{c}');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('normalises selected LaTeX text when the selection is not an equation object', async () => {
  const host = makeHost();
  host.app.Selection.InlineShapes = {
    Count: 1,
    Item() { return { Range: { Start: 5 } }; },
  };
  host.app.Selection.Text = 'a+b';
  host.app.Selection.Range.Text = 'a+b';
  const context = load(host, conversionResponder(host, 'a + b'));
  context.OnEquationToLatex({});
  await flush();

  assert.deepStrictEqual(host.state.requests.map((url) => url.includes('/equation')), [false]);
  assert.match(host.state.requests[0], /\/convert\?from=latex&to=latex/);
  assert.strictEqual(host.app.Selection.Range.Text, 'a + b');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('writes the converted LaTeX into the selection captured at the start', async () => {
  const host = makeHost();
  host.app.Selection.InlineShapes = {
    Count: 1,
    Item() { return { Range: { Start: 5 } }; },
  };
  host.app.Selection.Text = 'a+b';
  host.app.Selection.Range.Text = 'a+b';
  const context = load(host, conversionResponder(host, 'a + b'));
  const originalRange = host.app.Selection.Range;
  context.OnEquationToLatex({});
  host.app.Selection.Range = { Text: 'MOVED' };
  await flush();

  assert.strictEqual(originalRange.Text, 'a + b');
  assert.strictEqual(host.app.Selection.Range.Text, 'MOVED');
});

test('asks for an equation or LaTeX text when the selection is empty', async () => {
  const host = makeHost();
  host.app.Selection.InlineShapes = {
    Count: 1,
    Item() { return { Range: { Start: 5 } }; },
  };
  host.app.Selection.Text = '  ';
  host.app.Selection.Range.Text = '  ';
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.OnEquationToLatex({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /选中/);
});

// A host whose selection is LaTeX text in a paragraph, with a paste recorder
// that must stay untouched: "转为公式" imports a native Office Math snippet over
// the selection, so the document text, inserted snippet and paragraph format
// are what the tests observe.
function textHost() {
  const host = makeHost();
  host.state.text = 'A a+b B\r';
  host.state.selectionStart = 2;
  host.state.selectionEnd = 5;
  host.state.selectionText = '';
  host.app.Selection.InlineShapes = {
    Count: 0,
    Item() { return null; },
  };
  host.state.pastes = 0;
  host.app.Selection.Paste = () => {
    host.state.pastes += 1;
  };
  return host;
}

function snippetResponder(host, options) {
  const settings = options || {};
  return (url) => {
    host.state.requests.push(url);
    if (url.indexOf('/snippet') >= 0) {
      if (settings.snippetStatus) return { status: settings.snippetStatus, body: settings.snippetBody || 'refused' };
      return { status: 200, body: 'SNIPPET' };
    }
    return { status: 200, body: '{"latex":"a+b"}' };
  };
}

test('turns the selected LaTeX text into an Office equation through a native snippet', async () => {
  const host = textHost();
  const context = load(host, snippetResponder(host));
  context.OnLatexToEquation({});
  await flush();

  assert.strictEqual(host.state.requests.length, 1);
  assert.match(host.state.requests[0], /\/snippet\?latex=a%2Bb&form=inline&native=1/);
  assert.strictEqual(host.state.bodies[0], '');
  assert.deepStrictEqual(paragraphTexts(host), ['A ' + OBJECT + ' B']);
  assert.strictEqual(host.app.ActiveDocument.Paragraphs.Count, 1);
  assert.strictEqual(host.state.pastes, 0, 'the clipboard paste is not used');
  assert.strictEqual(host.state.removed.length, 1, 'the snippet is removed');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('conversion keeps the paragraph format of the selected LaTeX', async () => {
  const host = textHost();
  host.state.paragraphFormat = { Alignment: 2, LeftIndent: 72 };
  const context = load(host, snippetResponder(host));
  context.OnLatexToEquation({});
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A ' + OBJECT + ' B']);
  assert.strictEqual(host.state.paragraphFormatRestored.length, 1);
  const restored = host.state.paragraphFormatRestored[0];
  assert.strictEqual(restored.format.Alignment, 2);
  assert.strictEqual(restored.format.LeftIndent, 72);
});

test('a refused conversion snippet keeps the selected LaTeX text', async () => {
  const host = textHost();
  const context = load(host, snippetResponder(host, { snippetStatus: 500 }));
  context.OnLatexToEquation({});
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A a+b B']);
  assert.strictEqual(host.state.inserted.length, 0);
  assert.strictEqual(host.state.pastes, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /refused/);
});

test('a failed conversion import restores the selected LaTeX text', async () => {
  const host = textHost();
  host.state.insertFails = true;
  const context = load(host, snippetResponder(host));
  context.OnLatexToEquation({});
  await flush();

  assert.deepStrictEqual(paragraphTexts(host), ['A a+b B']);
  assert.strictEqual(host.state.inserted.length, 0);
  assert.strictEqual(host.state.removed.length, 1, 'the snippet is removed');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法插入公式/);
});

test('refuses to turn a selection that already holds an equation', async () => {
  const host = makeHost();
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.OnLatexToEquation({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /已经是公式/);
});

test('asks for LaTeX text when the selection is empty', async () => {
  const host = textHost();
  host.state.text = '\r';
  host.state.selectionStart = 0;
  host.state.selectionEnd = 0;
  host.state.selectionText = '  ';
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.OnLatexToEquation({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.strictEqual(host.state.pastes, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /选中/);
});

test('the smart toggle turns a selected equation into LaTeX', async () => {
  const host = makeHost();
  const context = load(host, conversionResponder(host, '\\frac{a+b}{c}'));
  context.OnToggleTex({});
  await flush();

  assert.match(host.state.requests[0], /\/equation\?index=1$/);
  assert.strictEqual(host.app.Selection.Range.Text, '\\frac{a+b}{c}');
  assert.strictEqual(host.state.pastes || 0, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('the smart toggle turns selected LaTeX text into an equation', async () => {
  const host = textHost();
  const context = load(host, snippetResponder(host));
  context.OnToggleTex({});
  await flush();

  assert.strictEqual(host.state.requests.length, 1);
  assert.match(host.state.requests[0], /\/snippet\?latex=a%2Bb&form=inline&native=1/);
  assert.deepStrictEqual(paragraphTexts(host), ['A ' + OBJECT + ' B']);
  assert.strictEqual(host.state.pastes, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('the smart toggle asks for an equation or LaTeX text when the selection is empty', async () => {
  const host = textHost();
  host.state.text = '\r';
  host.state.selectionStart = 0;
  host.state.selectionEnd = 0;
  host.state.selectionText = '';
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.OnToggleTex({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /智能切换/);
});

test('exports the selected equation object as a PNG next to the document', async () => {
  const host = makeHost();
  const context = load(host, conversionResponder(host, 'x+1'));
  context.OnExportPng({});
  await flush();

  assert.match(host.state.requests[0], /\/equation\?/);
  assert.match(host.state.requests[1], /\/convert\?from=latex&to=png/);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked.png', data: 'PNGDATA', closed: false },
  ]);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.png/);
});

test('reports an unreachable bridge from the conversion commands', async () => {
  const host = makeHost();
  const context = load(host, () => ({ network: true }));
  context.OnExportPng({});
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法连接本地转换服务/);
});

test('numbers the document and saves a numbered copy beside it', async () => {
  const host = makeHost();
  const docx = Buffer.from('NUMBERED').toString('base64');
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: JSON.stringify({ count: 3, docx }) };
  });
  context.window.prompt = () => 'chapter';
  context.OnNumberEquations({});
  await flush();

  assert.match(host.state.requests[0], /\/number\?style=chapter&side=right$/);
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked-numbered.docx', data: 'NUMBERED', closed: false },
  ]);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /3/);
  assert.match(host.state.alerts[0], /locked-numbered\.docx/);
});

test('batch converts the whole document into a separate copy', async () => {
  const host = makeHost();
  const docx = Buffer.from('CONVERTED').toString('base64');
  const report = {
    format: 'omath',
    mode: 'replace',
    total: 3,
    succeeded: 2,
    aborted: false,
    failures: [{ index: 2, location: '第 1 段', error: '读不出公式' }],
    entries: [],
  };
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: JSON.stringify({ report, docx }) };
  });
  context.window.prompt = () => 'omath';
  context.OnBatchConvert({});
  await flush();

  assert.match(host.state.requests[0], /\/batch\?to=omath&mode=replace$/);
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked-converted.docx', data: 'CONVERTED', closed: false },
  ]);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /成功 2/);
  assert.match(host.state.alerts[0], /读不出公式/);
});

test('resets equation preferences in a separate copy', async () => {
  const host = makeHost();
  const docx = Buffer.from('FORMATTED').toString('base64');
  const report = {
    preset: '紧凑',
    total: 2,
    succeeded: 1,
    aborted: false,
    failures: [{ index: 2, location: '第 2 段', error: '读不出公式' }],
    entries: [],
  };
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: JSON.stringify({ report, docx }) };
  });
  context.window.prompt = () => 'compact';
  context.OnFormatEquations({});
  await flush();

  assert.match(host.state.requests[0], /\/format-equations\?preset=compact$/);
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked-formatted.docx', data: 'FORMATTED', closed: false },
  ]);
  assert.strictEqual(host.state.reopened, 1, 'the copy is opened');
  assert.strictEqual(host.state.openedPath, 'C:\\docs\\locked-formatted.docx');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /成功 1/);
  assert.match(host.state.alerts[0], /读不出公式/);
});

test('a document without equation objects writes nothing', async () => {
  const host = makeHost();
  const context = load(host, () => ({
    status: 200,
    body: JSON.stringify({ report: { preset: '默认', total: 0, succeeded: 0, failures: [] } }),
  }));
  context.window.prompt = () => 'default';
  context.OnFormatEquations({});
  await flush();

  assert.deepStrictEqual(host.state.writes, []);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /没有找到可格式化的公式对象/);
});

test('a document whose objects all failed reports them without writing', async () => {
  const host = makeHost();
  const report = {
    preset: '紧凑',
    total: 2,
    succeeded: 0,
    aborted: false,
    failures: [
      { index: 1, location: '第 1 段', error: '读不出公式' },
      { index: 2, location: '第 2 段', error: '公式流损坏' },
    ],
    entries: [],
  };
  const context = load(host, () => ({ status: 200, body: JSON.stringify({ report }) }));
  context.window.prompt = () => 'compact';
  context.OnFormatEquations({});
  await flush();

  assert.deepStrictEqual(host.state.writes, []);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /全部 2 个失败/);
  assert.match(host.state.alerts[0], /读不出公式/);
});

test('a cancelled preset prompt sends no request', async () => {
  const host = makeHost();
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.window.prompt = () => null;
  context.OnFormatEquations({});
  await flush();

  assert.deepStrictEqual(host.state.requests, []);
  assert.deepStrictEqual(host.state.writes, []);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('lists every failed object, not just the first five', async () => {
  const host = makeHost();
  const failures = [];
  for (let index = 1; index <= 7; index += 1) {
    failures.push({ index, location: '第 ' + index + ' 段', error: '错误 ' + index });
  }
  const report = { preset: '紧凑', total: 7, succeeded: 0, aborted: false, failures, entries: [] };
  const context = load(host, () => ({ status: 200, body: JSON.stringify({ report }) }));
  context.window.prompt = () => 'compact';
  context.OnFormatEquations({});
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /错误 7/);
});

test('selection ordinals count equation objects in the selected range', () => {
  const host = makeHost();
  const shapes = [
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 10, End: 11 } },
    { OLEFormat: { ProgID: 'MathTypeRs.Equation.1' }, Range: { Start: 20, End: 21 } },
    { OLEFormat: { ProgID: 'Excel.Sheet.12' }, Range: { Start: 25, End: 26 } },
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 30, End: 31 } },
  ];
  host.app.ActiveDocument.InlineShapes = {
    Count: shapes.length,
    Item(index) { return shapes[index - 1]; },
  };
  host.app.Selection.Range = { Start: 9, End: 22 };
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  const first = context.selectedEquationOrdinals(host.app);
  assert.deepStrictEqual([...first.ordinals], [1, 2]);
  assert.strictEqual(first.count, 3);

  host.app.Selection.Range = { Start: 29, End: 32 };
  const second = context.selectedEquationOrdinals(host.app);
  assert.deepStrictEqual([...second.ordinals], [3]);
  assert.strictEqual(second.count, 3);
});

test('formats only the equations the selection covers', async () => {
  const host = makeHost();
  const shapes = [
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 10, End: 11 } },
    { OLEFormat: { ProgID: 'MathTypeRs.Equation.1' }, Range: { Start: 20, End: 21 } },
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 30, End: 31 } },
  ];
  host.app.ActiveDocument.InlineShapes = {
    Count: shapes.length,
    Item(index) { return shapes[index - 1]; },
  };
  host.app.Selection.Range = { Start: 9, End: 22 };
  const docx = Buffer.from('FORMATTED').toString('base64');
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        report: { preset: '剪贴板公式', total: 2, succeeded: 2, failures: [] },
        docx,
      }),
    };
  });
  context.window.prompt = (question) => {
    if (/范围/.test(question)) return 'selection';
    if (/基准/.test(question)) return 'clipboard';
    return '';
  };
  context.OnFormatEquations({});
  await flush();

  assert.match(
    host.state.requests[0],
    /\/format-equations\?from=clipboard&only=1,2&count=3&progid=MathTypeRs%2CEquation\.DSMT4$/
  );
  assert.strictEqual(host.state.writes.length, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /选中的 2 个公式/);
  assert.match(host.state.alerts[0], /剪贴板公式/);
});

test('a selection without an equation sends no request', async () => {
  const host = makeHost();
  host.app.ActiveDocument.InlineShapes = {
    Count: 1,
    Item() {
      return { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 40, End: 41 } };
    },
  };
  host.app.Selection.Range = { Start: 0, End: 5 };
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.window.prompt = (question) => (/范围/.test(question) ? 'selection' : 'clipboard');
  context.OnFormatEquations({});
  await flush();

  assert.deepStrictEqual(host.state.requests, []);
  assert.deepStrictEqual(host.state.writes, []);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /选区里没有公式对象/);
});

test('formats from the editor new-equation preferences', async () => {
  const host = makeHost();
  const docx = Buffer.from('FORMATTED').toString('base64');
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        report: { preset: '新公式偏好', total: 1, succeeded: 1, failures: [] },
        docx,
      }),
    };
  });
  const answers = ['document', 'new-equation'];
  context.window.prompt = () => answers.shift();
  context.OnFormatEquations({});
  await flush();

  assert.match(host.state.requests[0], /\/format-equations\?from=new-equation$/);
  assert.strictEqual(host.state.writes.length, 1);
});

test('exports the document as an HTML page beside it', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '<!DOCTYPE html><p>正文</p>' };
  });
  context.OnExportHtml({});
  await flush();

  assert.match(host.state.requests[0], /\/export-html$/);
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked.html', data: '<!DOCTYPE html><p>正文</p>', closed: false },
  ]);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.html/);
});

test('exports the HTML after confirming the disk version of a compatibility mode document', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '<p>兼容模式</p>' };
  });
  context.OnExportHtml({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.match(host.state.requests[0], /\/export-html$/);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked.html', data: '<p>兼容模式</p>', closed: false },
  ]);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.html/);
});

test('does not export the HTML when the disk version confirmation is declined', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '<p>x</p>' };
  });
  context.OnExportHtml({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.writes, []);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('reports a document property error before exporting the HTML', async () => {
  for (const field of ['FullName', 'Path', 'Name']) {
    const host = makeHost();
    Object.defineProperty(host.app.ActiveDocument, field, {
      configurable: true,
      get() {
        throw new Error('No directory');
      },
    });
    let requests = 0;
    const context = load(host, () => {
      requests += 1;
      return { status: 200, body: '<p>x</p>' };
    });
    context.OnExportHtml({});
    await flush();

    assert.strictEqual(requests, 0, field + ' error sends no request');
    assert.deepStrictEqual(host.state.writes, [], field + ' error writes no file');
    assert.strictEqual(host.state.alerts.length, 1, field + ' error shows one alert');
    assert.match(host.state.alerts[0], /No directory/);
    assert.match(host.state.alerts[0], /另存为 Word 文档（\.docx）/);
    assert.match(host.state.alerts[0], /保存前请先复制备份/);
  }
});

test('confirms the disk version when the Saved property cannot be read', async () => {
  const host = makeHost();
  Object.defineProperty(host.app.ActiveDocument, 'Saved', {
    configurable: true,
    get() {
      throw new Error('No directory');
    },
  });
  const messages = [];
  host.wps.confirm = (message) => {
    host.state.confirmed += 1;
    messages.push(message);
    return true;
  };
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '<p>saved</p>' };
  });
  context.OnExportHtml({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(messages.length, 1);
  assert.match(messages[0], /No directory/);
  assert.match(messages[0], /导出网页/);
  assert.match(host.state.requests[0], /\/export-html$/);
  assert.strictEqual(host.state.writes.length, 1);
});

test('other disk commands treat an unreadable Saved property as unsaved', async () => {
  const host = makeHost();
  Object.defineProperty(host.app.ActiveDocument, 'Saved', {
    configurable: true,
    get() {
      throw new Error('No directory');
    },
  });
  const messages = [];
  host.wps.confirm = (message) => {
    host.state.confirmed += 1;
    messages.push(message);
    return true;
  };
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        count: 1,
        docx: Buffer.from('NUMBERED').toString('base64'),
      }),
    };
  });
  context.window.prompt = () => 'plain';
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(messages.length, 1);
  assert.match(messages[0], /No directory/);
  assert.match(messages[0], /公式编号设置/);
  assert.match(host.state.requests[0], /\/number\?style=plain&side=right$/);
  assert.strictEqual(host.state.writes.length, 1);
});

test('other disk commands send nothing when an unreadable Saved property is declined', async () => {
  const host = makeHost();
  Object.defineProperty(host.app.ActiveDocument, 'Saved', {
    configurable: true,
    get() {
      throw new Error('No directory');
    },
  });
  const messages = [];
  host.wps.confirm = (message) => {
    host.state.confirmed += 1;
    messages.push(message);
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.window.prompt = () => 'plain';
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(messages.length, 1);
  assert.match(messages[0], /No directory/);
  assert.match(messages[0], /公式编号设置/);
  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.writes, []);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('asks to save a document without a path or file name before exporting the HTML', async () => {
  for (const field of ['FullName', 'Path', 'Name']) {
    const host = makeHost();
    host.app.ActiveDocument[field] = '';
    let requests = 0;
    const context = load(host, () => {
      requests += 1;
      return { status: 200, body: '<p>x</p>' };
    });
    context.OnExportHtml({});
    await flush();

    assert.strictEqual(requests, 0, field + ' missing sends no request');
    assert.deepStrictEqual(host.state.writes, [], field + ' missing writes no file');
    assert.strictEqual(host.state.alerts.length, 1, field + ' missing shows one alert');
    assert.match(host.state.alerts[0], /请先保存文档/);
    assert.match(host.state.alerts[0], /另存为 Word 文档（\.docx）/);
    assert.match(host.state.alerts[0], /保存前请先复制备份/);
  }
});

test('builds the HTML output path from the validated document location', async () => {
  const host = makeHost();
  const reads = { FullName: 0, Path: 0, Name: 0, Saved: 0 };
  const values = {
    FullName: 'C:\\docs\\locked.docx',
    Path: 'C:\\docs',
    Name: 'locked.docx',
    Saved: true,
  };
  for (const field of Object.keys(values)) {
    Object.defineProperty(host.app.ActiveDocument, field, {
      configurable: true,
      get() {
        reads[field] += 1;
        return values[field];
      },
    });
  }
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '<p>x</p>' };
  });
  context.OnExportHtml({});
  await flush();

  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked.html', data: '<p>x</p>', closed: false },
  ]);
  assert.deepStrictEqual(reads, { FullName: 1, Path: 1, Name: 1, Saved: 1 });
});

test('inserts a cross-reference at the caret paragraph and reopens the document', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  let sawClosed = null;
  const crossref = Buffer.from('CROSSREF').toString('base64');
  const context = load(host, (url) => {
    host.state.requests.push(url);
    sawClosed = host.state.closed;
    return {
      status: 200,
      body: JSON.stringify({ bookmark: 'ZEqnNum100000', docx: crossref }),
    };
  });
  context.window.prompt = () => 'latest';
  context.OnCrossReference({});
  await flush();

  assert.strictEqual(sawClosed, true, 'the document is closed while the bridge works');
  assert.match(host.state.requests[0], /\/crossref\?to=latest&at=1$/);
  assert.deepStrictEqual([...host.state.bodies[0]], [...Buffer.from('ORIGINAL')]);
  assert.deepStrictEqual(host.state.writes, [
    { path: 'C:\\docs\\locked.docx', data: 'CROSSREF', closed: true },
  ]);
  assert.strictEqual(host.state.reopened, 1, 'the document is reopened');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /交叉引用已插入（ZEqnNum100000）。/);
});

test('sends the chosen equation number to the cross-reference command', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        bookmark: 'ZEqnNum100002',
        docx: Buffer.from('UPDATED').toString('base64'),
      }),
    };
  });
  context.window.prompt = () => '3';
  context.OnCrossReference({});
  await flush();

  assert.match(host.state.requests[0], /\/crossref\?to=3&at=1$/);
});

test('reopens and reports the bridge error when no equation is numbered', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 400, body: 'the document has no numbered equation to reference' };
  });
  context.window.prompt = () => 'latest';
  context.OnCrossReference({});
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /没有可用于交叉引用的编号公式/);
});

test('does not request the bridge when the format prompt is cancelled', async () => {
  const host = makeHost();
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.window.prompt = () => null;
  context.OnNumberEquations({});
  context.OnBatchConvert({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('does not read the document when the unsaved-changes confirmation is declined', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.window.prompt = () => 'plain';
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('does not read the selected object when the unsaved confirmation is declined', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.OnEquationToLatex({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('explains a selection without an equation object instead of repeating the bridge status', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(host, () => ({
    status: 400,
    body: 'no equation object 1 in the document',
  }));
  context.OnEquationToLatex({});
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /没有可编辑的公式对象/);
  assert.doesNotMatch(host.state.alerts[0], /HTTP/);
  assert.doesNotMatch(host.state.alerts[0], /no equation object/);
});

test('does not read the document while an insert is running', async () => {
  const host = makeHost();
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.inserting = true;
  context.OnEquationToLatex({});
  context.OnExportPng({});
  context.OnNumberEquations({});
  context.OnBatchConvert({});
  context.OnExportHtml({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('refuses a document command while an editing session is running', async () => {
  const host = makeHost();
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{}' };
  });
  context.activating = true;
  context.OnExportHtml({});
  await flush();

  assert.strictEqual(requests, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /正在编辑器中编辑/);
});

test('reports an unreadable numbering answer', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(host, () => ({ status: 200, body: 'not json' }));
  context.window.prompt = () => 'plain';
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法解析/);
  assert.deepStrictEqual(host.state.writes, []);
});

test('reports an unexpected batch answer', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const context = load(host, () => ({
    status: 200,
    body: JSON.stringify({ report: { mode: 'report' } }),
  }));
  context.window.prompt = () => 'omath';
  context.OnBatchConvert({});
  await flush();

  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /意外的结果形态/);
  assert.deepStrictEqual(host.state.writes, []);
});

test('reopens and reports a failed cross-reference write-back', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  host.state.writeFails = 'C:\\docs\\locked.docx';
  const context = load(host, () => ({
    status: 200,
    body: JSON.stringify({
      bookmark: 'ZEqnNum100000',
      docx: Buffer.from('UPDATED').toString('base64'),
    }),
  }));
  context.window.prompt = () => 'latest';
  context.OnCrossReference({});
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /写回文档失败/);
});

// --- web input dialogs (issue #252) ---
//
// WPS Linux 12.1.2 has no window.prompt. The five commands collect their input
// through a WPS web dialog page that shares PluginStorage with the add-in.

const dialogModifyRequest = () => ({
  title: '修改章节断点',
  okLabel: '确定',
  cancelLabel: '取消',
  fields: [
    {
      name: 'operation',
      label: '修改什么',
      type: 'select',
      value: 'chapter',
      options: [
        { value: 'chapter', label: 'chapter（章号）' },
        { value: 'section', label: 'section（节号）' },
        { value: 'delete', label: 'delete（删除断点）' },
      ],
    },
    {
      name: 'value',
      label: '新的章号或节号（1 起的整数）',
      type: 'text',
      value: '1',
      pattern: '^[1-9]\\d*$',
      patternMessage: '新值必须是 1 起的整数。',
      showWhen: { field: 'operation', values: ['chapter', 'section'] },
    },
  ],
});

// A minimal DOM stub runs the inline script of dialog.html so the form layout,
// validation and PluginStorage answer stay covered without a browser.
function loadDialogPage(request) {
  const html = fs.readFileSync(path.join(__dirname, 'dialog.html'), 'utf8');
  const match = /<script>([\s\S]*?)<\/script>/.exec(html);
  assert.ok(match, 'dialog.html carries an inline script');
  const elements = {};
  function makeElement(tag) {
    return {
      tagName: String(tag).toUpperCase(),
      children: [],
      style: {},
      className: '',
      textContent: '',
      value: '',
      disabled: false,
      appendChild(child) {
        this.children.push(child);
        return child;
      },
      focus() {},
    };
  }
  for (const id of ['title', 'form', 'fields', 'error', 'ok', 'cancel']) {
    elements[id] = makeElement(id === 'form' ? 'form' : 'div');
  }
  const document = {
    createElement: makeElement,
    getElementById(id) {
      return elements[id];
    },
    onkeydown: null,
  };
  const items = new Map();
  const storage = {
    getItem(key) {
      return items.has(key) ? items.get(key) : null;
    },
    setItem(key, value) {
      items.set(key, String(value));
    },
    removeItem(key) {
      items.delete(key);
    },
  };
  const win = {
    location: { search: '?key=token1' },
    closed: 0,
    close() {
      this.closed += 1;
    },
    wps: { PluginStorage: storage },
  };
  if (request !== undefined) {
    items.set('mathTypeRsDialogRequest.token1', JSON.stringify(request));
  }
  vm.runInNewContext(match[1], {
    window: win,
    document,
    wps: win.wps,
    JSON,
    RegExp,
    String,
    decodeURIComponent,
  });
  return {
    win,
    document,
    items,
    rows: elements.fields.children,
    error: elements.error,
    form: elements.form,
    ok: elements.ok,
    cancel: elements.cancel,
    resultKey: 'mathTypeRsDialogResult.token1',
  };
}

test('the dialog page validates the form, hides conditional fields and returns the values', () => {
  const page = loadDialogPage(dialogModifyRequest());

  assert.strictEqual(page.ok.textContent, '确定');
  assert.strictEqual(page.cancel.textContent, '取消');
  assert.strictEqual(page.rows.length, 2);
  const operation = page.rows[0].children[1];
  const value = page.rows[1].children[1];
  assert.strictEqual(operation.value, 'chapter');
  assert.strictEqual(page.rows[1].className, 'field');

  operation.value = 'delete';
  operation.onchange();
  assert.strictEqual(page.rows[1].className, 'field hidden');
  assert.strictEqual(value.disabled, true);

  page.form.onsubmit({ preventDefault() {} });
  assert.deepStrictEqual(JSON.parse(page.items.get(page.resultKey)), {
    values: { operation: 'delete' },
  });
  assert.strictEqual(page.win.closed, 1);
});

test('the dialog page rejects an invalid value without closing', () => {
  const page = loadDialogPage(dialogModifyRequest());
  const operation = page.rows[0].children[1];
  const value = page.rows[1].children[1];

  value.value = '0';
  page.form.onsubmit({ preventDefault() {} });
  assert.strictEqual(page.error.textContent, '新值必须是 1 起的整数。');
  assert.strictEqual(page.items.has(page.resultKey), false);
  assert.strictEqual(page.win.closed, 0);

  value.value = '5';
  operation.value = 'section';
  page.form.onsubmit({ preventDefault() {} });
  assert.deepStrictEqual(JSON.parse(page.items.get(page.resultKey)), {
    values: { operation: 'section', value: '5' },
  });
  assert.strictEqual(page.win.closed, 1);
});

test('the dialog page cancels with the cancel button or Escape and reports a missing request', () => {
  const page = loadDialogPage(dialogModifyRequest());
  page.cancel.onclick();
  assert.deepStrictEqual(JSON.parse(page.items.get(page.resultKey)), { cancelled: true });
  assert.strictEqual(page.win.closed, 1);

  const second = loadDialogPage(dialogModifyRequest());
  second.document.onkeydown({ keyCode: 27, preventDefault() {} });
  assert.deepStrictEqual(JSON.parse(second.items.get(second.resultKey)), { cancelled: true });
  assert.strictEqual(second.win.closed, 1);

  const missing = loadDialogPage();
  assert.strictEqual(missing.ok.style.display, 'none');
  assert.match(missing.error.textContent, /无法读取对话框内容/);
});

test('the dialog page honours an ignore-case pattern and shows its message', () => {
  const page = loadDialogPage({
    title: '交叉引用',
    fields: [
      {
        name: 'target',
        label: '引用第几个编号公式？（数字，或 latest 表示最近一个）',
        type: 'text',
        value: 'latest',
        pattern: '^(?:\\d+|latest)$',
        ignoreCase: true,
        patternMessage: '请输入数字，或 latest 表示最近一个编号公式。',
      },
    ],
  });
  const input = page.rows[0].children[1];
  input.value = 'nope';
  page.form.onsubmit({ preventDefault() {} });
  assert.strictEqual(page.error.textContent, '请输入数字，或 latest 表示最近一个编号公式。');
  assert.strictEqual(page.items.has(page.resultKey), false);

  input.value = 'LATEST';
  page.form.onsubmit({ preventDefault() {} });
  assert.deepStrictEqual(JSON.parse(page.items.get(page.resultKey)), {
    values: { target: 'LATEST' },
  });
});

test('opens a web dialog for modifying a break and applies the submitted values', async () => {
  const host = makeHost();
  const records = withWebDialog(host, {
    onShow(record) {
      record.answer({ operation: 'chapter', value: '5' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"at":2,"chapter":5}' };
  });
  context.OnModifyBreak({});
  await flush();

  assert.strictEqual(records.length, 1);
  const shown = records[0];
  assert.strictEqual(
    shown.url.indexOf('http://127.0.0.1:3890/MathTypeRs_1.4.1/dialog.html?key='),
    0
  );
  assert.strictEqual(shown.title, 'MathType-rs');
  assert.strictEqual(shown.request.title, '修改章节断点');
  assert.strictEqual(shown.request.okLabel, '确定');
  assert.strictEqual(shown.request.cancelLabel, '取消');
  assert.deepStrictEqual(
    shown.request.fields.map((field) => field.name),
    ['operation', 'value']
  );
  assert.deepStrictEqual(
    shown.request.fields[0].options.map((option) => option.value),
    ['chapter', 'section', 'delete']
  );
  assert.deepStrictEqual(
    shown.request.fields[1].showWhen,
    { field: 'operation', values: ['chapter', 'section'] }
  );
  assert.strictEqual(shown.request.fields[1].pattern, '^[1-9]\\d*$');
  assert.strictEqual(shown.deleted, true, 'the dialog is destroyed afterwards');
  assert.strictEqual(host.state.dialogStorage.has(shown.requestKey), false);
  assert.strictEqual(host.state.dialogStorage.has(shown.resultKey), false);
  assert.match(commandRequests(host)[0], /\/modify-break\?para=1&chapter=5&/);
  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /断点已改为章号 5（第 2 个）/);
});

test('the modify dialog can delete a break without asking for a value', async () => {
  const host = makeHost();
  withWebDialog(host, {
    onShow(record) {
      record.answer({ operation: 'delete' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"at":1}' };
  });
  context.OnModifyBreak({});
  await flush();

  assert.match(commandRequests(host)[0], /\/modify-break\?para=1&delete=1&/);
  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /章节断点已删除（第 1 个）/);
});

test('opens a web dialog for a cross-reference target and uses the answer', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  const records = withWebDialog(host, {
    onShow(record) {
      record.answer({ target: '3' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        bookmark: 'ZEqnNum100002',
        docx: Buffer.from('UPDATED').toString('base64'),
      }),
    };
  });
  context.OnCrossReference({});
  await flush();

  assert.strictEqual(records.length, 1);
  assert.strictEqual(records[0].request.title, '交叉引用');
  assert.strictEqual(records[0].request.fields[0].pattern, '^(?:\\d+|latest)$');
  assert.strictEqual(records[0].request.fields[0].ignoreCase, true);
  assert.strictEqual(records[0].deleted, true);
  assert.match(host.state.requests[0], /\/crossref\?to=3&at=1$/);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /交叉引用已插入（ZEqnNum100002）。/);
});

test('a malformed dialog answer is reported instead of sending a request', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = true;
  withWebDialog(host, {
    onShow(record) {
      record.answer({ target: 'nope' });
    },
  });
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.OnCrossReference({});
  await flush();

  assert.deepStrictEqual(host.state.requests, []);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /latest/);
});

test('opens a web dialog for the numbering style', async () => {
  const host = makeHost();
  const records = withWebDialog(host, {
    onShow(record) {
      record.answer({ style: 'chapter' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return { status: 200, body: JSON.stringify({ count: 3, docx: Buffer.from('NUMBERED').toString('base64') }) };
  });
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(records.length, 1);
  assert.strictEqual(records[0].request.title, '公式编号设置');
  assert.deepStrictEqual(
    records[0].request.fields[0].options.map((option) => option.value),
    ['plain', 'chapter', 'section', 'paragraph']
  );
  assert.match(host.state.requests[0], /\/number\?style=chapter&side=right$/);
  assert.deepStrictEqual(host.state.alerts.length, 1);
});

test('opens one web dialog for the format scope, baseline and preset', async () => {
  const host = makeHost();
  const shapes = [
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 10, End: 11 } },
    { OLEFormat: { ProgID: 'MathTypeRs.Equation.1' }, Range: { Start: 20, End: 21 } },
    { OLEFormat: { ProgID: 'Equation.DSMT4' }, Range: { Start: 30, End: 31 } },
  ];
  host.app.ActiveDocument.InlineShapes = {
    Count: shapes.length,
    Item(index) {
      return shapes[index - 1];
    },
  };
  host.app.Selection.Range = { Start: 9, End: 22 };
  const records = withWebDialog(host, {
    onShow(record) {
      record.answer({ scope: 'selection', source: 'preset', preset: 'compact' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        report: { preset: '紧凑', total: 2, succeeded: 2, failures: [] },
        docx: Buffer.from('FORMATTED').toString('base64'),
      }),
    };
  });
  context.OnFormatEquations({});
  await flush();

  assert.strictEqual(records.length, 1);
  assert.strictEqual(records[0].request.title, '格式化公式');
  assert.deepStrictEqual(
    records[0].request.fields.map((field) => field.name),
    ['scope', 'source', 'preset']
  );
  assert.deepStrictEqual(
    records[0].request.fields[2].showWhen,
    { field: 'source', values: ['preset'] }
  );
  assert.match(
    host.state.requests[0],
    /\/format-equations\?preset=compact&only=1,2&count=3&progid=MathTypeRs%2CEquation\.DSMT4$/
  );
  assert.strictEqual(host.state.writes.length, 1);
});

test('opens a web dialog for the batch conversion format', async () => {
  const host = makeHost();
  const records = withWebDialog(host, {
    onShow(record) {
      record.answer({ format: 'png' });
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({
        report: { mode: 'replace', total: 2, succeeded: 2, failures: [] },
        docx: Buffer.from('CONVERTED').toString('base64'),
      }),
    };
  });
  context.OnBatchConvert({});
  await flush();

  assert.strictEqual(records.length, 1);
  assert.strictEqual(records[0].request.title, '批量转换');
  assert.deepStrictEqual(
    records[0].request.fields[0].options.map((option) => option.value),
    ['latex', 'mathml', 'omath', 'png']
  );
  assert.match(host.state.requests[0], /\/batch\?to=png&mode=replace$/);
});

test('a cancelled web dialog sends no request from any of the five commands', async () => {
  const commands = [
    'OnModifyBreak',
    'OnCrossReference',
    'OnNumberEquations',
    'OnFormatEquations',
    'OnBatchConvert',
  ];
  for (const command of commands) {
    const host = makeHost();
    host.app.ActiveDocument.Saved = true;
    const records = withWebDialog(host, {
      onShow(record) {
        record.cancel();
      },
    });
    const context = load(host, () => {
      throw new Error('no request expected for ' + command);
    });
    context[command]({});
    await flush();

    assert.strictEqual(records.length, 1, command + ' opens its dialog');
    assert.strictEqual(records[0].deleted, true, command + ' destroys its dialog');
    assert.strictEqual(host.state.dialogStorage.size, 0, command + ' clears its storage keys');
    assert.deepStrictEqual(host.state.requests, [], command + ' sends no request');
    assert.deepStrictEqual(host.state.alerts, [], command + ' shows no error');
  }
});

test('closing the web dialog without submitting cancels the command', async () => {
  const host = makeHost();
  const records = withWebDialog(host, { onShow() {} });
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.OnBatchConvert({});
  assert.strictEqual(records.length, 1);
  assert.strictEqual(records[0].visible, true);
  assert.ok(host.state.dialogStorage.has(records[0].requestKey), 'the request stays while the dialog is open');

  records[0].close();
  await waitFor(() => records[0].deleted);
  assert.deepStrictEqual(host.state.requests, []);
  assert.deepStrictEqual(host.state.alerts, []);
  assert.strictEqual(host.state.dialogStorage.size, 0);
});

test('a web dialog left open times out and cancels the command', async () => {
  const host = makeHost();
  const records = withWebDialog(host, { onShow() {} });
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.DIALOG_POLL_MS = 1;
  context.DIALOG_TIMEOUT_MS = 30;
  context.OnBatchConvert({});
  assert.strictEqual(records.length, 1);
  assert.ok(
    await waitFor(() => records[0].deleted),
    'the dialog is destroyed after the timeout'
  );
  assert.strictEqual(host.state.dialogStorage.size, 0, 'the storage keys are cleared');
  assert.deepStrictEqual(host.state.requests, []);
  assert.deepStrictEqual(host.state.alerts, []);
});

test('falls back to window.prompt when the host cannot open a web dialog', async () => {
  const host = makeHost();
  withWebDialog(host);
  host.wps.CreateWebDialog = () => {
    throw new Error('dialog unavailable');
  };
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({ count: 2, docx: Buffer.from('NUMBERED').toString('base64') }),
    };
  });
  context.window.prompt = () => 'paragraph';
  context.OnNumberEquations({});
  await flush();

  assert.match(host.state.requests[0], /\/number\?style=paragraph&side=right$/);
  assert.strictEqual(host.state.confirmed, 0);
  assert.strictEqual(host.state.dialogStorage.size, 0, 'the abandoned request key is removed');
});

test('a file URL add-in keeps using window.prompt instead of a web dialog', async () => {
  const host = makeHost();
  const records = withWebDialog(host, {
    onShow(record) {
      throw new Error('no web dialog expected');
    },
  });
  const context = load(host, (url) => {
    host.state.requests.push(url);
    return {
      status: 200,
      body: JSON.stringify({ count: 1, docx: Buffer.from('NUMBERED').toString('base64') }),
    };
  });
  context.window.location.href = 'file:///C:/Users/me/AppData/Roaming/kingsoft/wps/jsaddons/MathTypeRs_1.4.1/index.html';
  context.window.prompt = () => 'section';
  context.OnNumberEquations({});
  await flush();

  assert.strictEqual(records.length, 0);
  assert.match(host.state.requests[0], /\/number\?style=section&side=right$/);
});

test('a host without prompt confirms the default values and continues', async () => {
  const cases = [
    { command: 'OnModifyBreak', pattern: /\/modify-break\?para=1&chapter=1&/ },
    { command: 'OnCrossReference', pattern: /\/crossref\?to=latest&at=1$/ },
    { command: 'OnNumberEquations', pattern: /\/number\?style=plain&side=right$/ },
    { command: 'OnFormatEquations', pattern: /\/format-equations\?preset=default$/ },
    { command: 'OnBatchConvert', pattern: /\/batch\?to=omath&mode=replace$/ },
  ];
  for (const entry of cases) {
    const host = makeHost();
    host.app.ActiveDocument.Saved = true;
    const messages = [];
    host.wps.confirm = (message) => {
      host.state.confirmed += 1;
      messages.push(message);
      return true;
    };
    const context = load(host, (url) => {
      host.state.requests.push(url);
      if (/\/crossref/.test(url)) {
        return {
          status: 200,
          body: JSON.stringify({
            bookmark: 'ZEqnNum1',
            docx: Buffer.from('UPDATED').toString('base64'),
          }),
        };
      }
      if (/\/number/.test(url)) {
        return {
          status: 200,
          body: JSON.stringify({ count: 1, docx: Buffer.from('N').toString('base64') }),
        };
      }
      if (/\/format-equations/.test(url)) {
        return {
          status: 200,
          body: JSON.stringify({
            report: { preset: '默认', total: 1, succeeded: 1, failures: [] },
            docx: Buffer.from('F').toString('base64'),
          }),
        };
      }
      if (/\/batch/.test(url)) {
        return {
          status: 200,
          body: JSON.stringify({
            report: { mode: 'replace', total: 1, succeeded: 1, failures: [] },
            docx: Buffer.from('B').toString('base64'),
          }),
        };
      }
      return { status: 200, body: '{"ok":true,"at":1}' };
    });
    context[entry.command]({});
    await flush();

    assert.strictEqual(messages.length, 1, entry.command + ' asks before using defaults');
    assert.match(messages[0], /默认值/, entry.command + ' names the defaults it uses');
    assert.match(commandRequests(host)[0], entry.pattern, entry.command + ' sends its default request');
  }
});

test('declining the default prompt confirmation sends no request', async () => {
  const host = makeHost();
  host.wps.confirm = (message) => {
    host.state.confirmed += 1;
    host.state.confirmMessage = message;
    return false;
  };
  const context = load(host, () => {
    throw new Error('no request expected');
  });
  context.OnBatchConvert({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.match(host.state.confirmMessage, /默认值/);
  assert.deepStrictEqual(host.state.requests, []);
  assert.deepStrictEqual(host.state.alerts, []);
});

// The ribbon is the add-in's UI contract: WPS reads it once per start-up and
// dispatches each button by the callback name written here.

test('the ribbon lays out five task groups in MathType order', () => {
  const layout = ribbonGroups(ribbon).map((group) => [group.attrs.label, group.buttons.length]);
  assert.deepStrictEqual(layout, [
    ['插入公式', 4],
    ['编号', 5],
    ['编辑与转换', 6],
    ['文档', 3],
    ['服务', 1],
  ]);
});

test('numbering commands live in the numbering group', () => {
  const groups = ribbonGroups(ribbon);
  const labels = (label) => groups.find((group) => group.attrs.label === label).buttons.map((b) => b.label);
  assert.deepStrictEqual(labels('编号'), ['下一章', '下一节', '修改章节断点…', '交叉引用', '公式编号设置']);
  assert.deepStrictEqual(labels('文档'), ['格式化公式…', '批量转换…', '导出网页']);
});

test('every ribbon button names its action, icon and tooltips', () => {
  const buttons = ribbonGroups(ribbon).flatMap((group) => group.buttons);
  const ids = buttons.map((button) => button.id);
  assert.strictEqual(new Set(ids).size, ids.length, 'button ids are unique');
  for (const button of buttons) {
    for (const attr of ['label', 'screentip', 'supertip', 'getImage', 'onAction']) {
      assert.ok(button[attr], `${button.id} has no ${attr}`);
    }
  }
});

test('every ribbon button action names a function in the add-in', () => {
  const context = {};
  vm.runInNewContext(source, context);
  for (const button of ribbonGroups(ribbon).flatMap((group) => group.buttons)) {
    assert.strictEqual(
      typeof context[button.onAction],
      'function',
      `${button.id} calls ${button.onAction}, which main.js does not define`
    );
  }
});

test('the ribbon uses both ribbon button sizes', () => {
  const buttons = ribbonGroups(ribbon).flatMap((group) => group.buttons);
  assert.ok(buttons.some((button) => button.size === 'large'), 'no large button');
  assert.ok(buttons.some((button) => !button.size), 'no normal-size button');
});

test('the chapter and section buttons reserve their #131 callbacks', () => {
  const buttons = ribbonGroups(ribbon).flatMap((group) => group.buttons);
  const action = (label) => buttons.find((button) => button.label === label).onAction;
  assert.strictEqual(action('下一章'), 'OnInsertChapterBreak');
  assert.strictEqual(action('下一节'), 'OnInsertSectionBreak');
});

const iconNames = [
  'insert_inline.png',
  'insert_display.png',
  'insert_numbered_right.png',
  'insert_numbered_left.png',
  'chapter_break.png',
  'section_break.png',
  'modify_break.png',
  'cross_reference.png',
  'numbering_settings.png',
  'edit_equation.png',
  'copy_equation.png',
  'to_latex.png',
  'to_equation.png',
  'toggle.png',
  'export_png.png',
  'format_equations.png',
  'batch_convert.png',
  'export_html.png',
  'check_bridge.png',
].map((name) => `images/${name}`);

test('every ribbon button resolves to a 32x32 icon file', () => {
  const context = {};
  vm.runInNewContext(source, context);
  const used = [];
  for (const button of ribbonGroups(ribbon).flatMap((group) => group.buttons)) {
    assert.strictEqual(button.getImage, 'GetImage', `${button.id} does not use GetImage`);
    const icon = context.GetImage({ Id: button.id });
    assert.strictEqual(context.GetImage({ id: button.id }), icon, `${button.id} resolves a lower-case control id`);
    assert.match(icon || '', /^images\/[a-z_]+\.png$/, `${button.id} has no icon path`);
    const file = path.join(__dirname, icon);
    assert.ok(fs.existsSync(file), `${button.id} points at a missing file: ${icon}`);
    const png = fs.readFileSync(file);
    assert.deepStrictEqual([...png.subarray(0, 4)], [0x89, 0x50, 0x4e, 0x47], `${icon} is not a PNG`);
    assert.strictEqual(png.readUInt32BE(16), 32, `${icon} is not 32 px wide`);
    assert.strictEqual(png.readUInt32BE(20), 32, `${icon} is not 32 px tall`);
    used.push(icon);
  }
  assert.deepStrictEqual([...new Set(used)].sort(), [...iconNames].sort());
  const onDisk = fs.readdirSync(path.join(__dirname, 'images')).filter((f) => f.endsWith('.png')).map((f) => `images/${f}`);
  assert.deepStrictEqual(onDisk.sort(), [...iconNames].sort());
});

test('copying an equation posts to a path the bridge routes', async () => {
  const host = makeHost();
  let requested = null;
  const context = load(host, (url) => {
    if (url.indexOf('/clipboard') >= 0) requested = url;
    return { status: 200, body: '{"ok":true,"latex":"x"}' };
  });
  context.OnCopyEquation(null);
  await flush();
  assert.ok(requested, 'the copy command sends a request');
  const pathname = requested.replace(/^http:\/\/[^/]+/, '').split('?')[0];
  assert.ok(
    bridgeRoutePaths().includes(pathname),
    `${pathname} is not in the bridge route table: ${bridgeRoutePaths().join(', ')}`
  );
  assert.deepStrictEqual(host.state.alerts, []);
});

function healthResponder(documentAnswer) {
  return (url) => {
    if (url.indexOf('/document-health') >= 0) {
      if (documentAnswer && typeof documentAnswer.status === 'number') return documentAnswer;
      return { status: 200, body: JSON.stringify(documentAnswer) };
    }
    return { status: 200, body: 'ok' };
  };
}

test('the health check reports the installed add-in version and checks the saved document', async () => {
  const host = makeHost();
  const installed = source.replace('__MATHTYPE_RS_VERSION__', '1.2.3');
  const context = load(
    host,
    healthResponder({ equations: 2, missing_embeddings: [], wps_wrapped: [], literal_scripts: [], ok: true }),
    installed
  );
  context.OnCheckBridge();
  await flush();
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /转换服务正常/);
  assert.match(host.state.alerts[0], /加载项版本：1\.2\.3/);
  assert.match(host.state.alerts[0], /文档公式对象检查：2 个，未发现 WPS 改写或嵌入数据丢失/);
  assert.strictEqual(host.state.sent[1].url.replace(/^http:\/\/[^/]+/, ''), '/document-health');
  assert.strictEqual(host.state.sent[1].method, 'POST');
  assert.strictEqual(host.state.sent[1].headers['Content-Type'], 'application/octet-stream');
  assert.strictEqual(host.state.sent[1].body.length, 'ORIGINAL'.length);
});

test('an unstamped source copy says it is not installed instead of showing the placeholder', async () => {
  const host = makeHost();
  const context = load(
    host,
    healthResponder({ equations: 0, missing_embeddings: [], wps_wrapped: [], literal_scripts: [], ok: true })
  );
  context.OnCheckBridge();
  await flush();
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /加载项版本：未安装/);
  assert.doesNotMatch(host.state.alerts[0], /__MATHTYPE_RS_VERSION__/);
  assert.match(host.state.alerts[0], /磁盘版本里没有 MathType 公式对象/);
});

test('the health check reports missing embeddings, WPS wrapping and literal scripts', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(
    host,
    healthResponder({
      equations: 3,
      missing_embeddings: [1],
      wps_wrapped: [2],
      literal_scripts: [3],
      ok: false,
    })
  );
  context.OnCheckBridge();
  await flush();
  assert.strictEqual(host.state.alerts.length, 1);
  const report = host.state.alerts[0];
  assert.match(report, /转换服务正常/);
  assert.match(report, /第 1 个公式对象缺少嵌入数据/);
  assert.match(report, /第 2 个公式对象已被 WPS 重新包装/);
  assert.match(report, /第 3 个公式对象含字面 \^ 或 _/);
  assert.match(report, /当前文档有未保存修改，检查的是磁盘上的已保存版本。/);
});

test('the health check keeps the service verdict when the document check fails', async () => {
  const host = makeHost();
  const context = load(host, healthResponder({ status: 500, body: 'cannot inspect' }));
  context.OnCheckBridge();
  await flush();
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /转换服务正常/);
  assert.match(host.state.alerts[0], /文档公式对象检查失败/);
});

test('the health check does not inspect a document that is not saved as docx', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Name = 'locked.wps';
  const context = load(host, healthResponder({ equations: 0, missing_embeddings: [], wps_wrapped: [], literal_scripts: [], ok: true }));
  context.OnCheckBridge();
  await flush();
  assert.strictEqual(host.state.alerts.length, 1);
  assert.strictEqual(host.state.sent.length, 1);
  assert.match(host.state.alerts[0], /转换服务正常/);
});

// The bridge publishes its port and bearer token in the user data directory.
// The source copy derives that directory from the host; the installers stamp it.

test('save-first prompts warn that WPS saving rewrites equation objects', () => {
  const host = makeHost();
  host.app.ActiveDocument.Saved = false;
  const context = load(host, () => ({ status: 200, body: 'ok' }));
  assert.strictEqual(context.requireSavedDocument(host.app.ActiveDocument, 'act.insert_break'), false);
  assert.match(host.state.alerts[0], /请先保存文档/);
  assert.match(host.state.alerts[0], /保存与另存会重写文档里的 MathType 公式对象/);
  assert.match(host.state.alerts[0], /批量转换/);
  const failure = context.bridgeFailureMessage(context.bridgeHttpError(400, 'no equation object 2 in the document'));
  assert.match(failure, /文档里没有可编辑的公式对象/);
  assert.match(failure, /保存前请先复制备份/);
});

const DISCOVERY_PATH = 'C:\\Users\\me\\AppData\\Roaming\\mathtype-rs\\bridge.json';

function discoveryFile(port, token) {
  return JSON.stringify({
    protocol: 2,
    port,
    token,
    pid: 7,
    version: '1.1.0',
    staging: 'C:\\temp\\mathtype-rs-bridge'
  });
}

test('the discovery file names the port and token every request uses', () => {
  const host = makeHost();
  host.state.files[DISCOVERY_PATH] = discoveryFile(43210, 'secret-token');
  const context = load(host, () => ({ status: 200, body: 'ok' }));

  const endpoint = context.bridgeEndpoint();
  assert.strictEqual(endpoint.base, 'http://127.0.0.1:43210');
  assert.strictEqual(endpoint.token, 'secret-token');
});

test('without a discovery file the legacy fixed address is used and no token is sent', async () => {
  const host = makeHost();
  const context = load(host, () => ({ status: 200, body: 'ok' }));

  const endpoint = context.bridgeEndpoint();
  assert.strictEqual(endpoint.base, 'http://127.0.0.1:8760');
  assert.strictEqual(endpoint.token, '');

  context.bridgeGet('/health', () => {});
  await flush();
  assert.strictEqual(host.state.sent[0].url, 'http://127.0.0.1:8760/health');
  assert.strictEqual(host.state.sent[0].headers.Authorization, undefined);
});

test('a request carries the discovery bearer token', async () => {
  const host = makeHost();
  host.state.files[DISCOVERY_PATH] = discoveryFile(43210, 'secret-token');
  const context = load(host, () => ({ status: 200, body: 'ok' }));

  context.bridgeGet('/health', () => {});
  await flush();

  assert.strictEqual(host.state.sent[0].url, 'http://127.0.0.1:43210/health');
  assert.strictEqual(host.state.sent[0].headers.Authorization, 'Bearer secret-token');
});

test('a 401 rereads the discovery file and retries with the new token', async () => {
  const host = makeHost();
  host.state.files[DISCOVERY_PATH] = discoveryFile(43210, 'old-token');
  let calls = 0;
  const context = load(host, (url, xhr) => {
    calls += 1;
    if (xhr.headers.Authorization === 'Bearer old-token') {
      host.state.files[DISCOVERY_PATH] = discoveryFile(43211, 'new-token');
      return { status: 401, body: 'missing or invalid bearer token' };
    }
    return { status: 200, body: 'ok' };
  });

  let answer = null;
  context.bridgeGet('/health', (err, body) => { answer = { err, body }; });
  await flush();

  assert.strictEqual(calls, 2, 'the request is sent exactly twice');
  assert.strictEqual(host.state.sent[0].url, 'http://127.0.0.1:43210/health');
  assert.strictEqual(host.state.sent[1].url, 'http://127.0.0.1:43211/health');
  assert.strictEqual(host.state.sent[1].headers.Authorization, 'Bearer new-token');
  assert.strictEqual(answer.err, null);
  assert.strictEqual(answer.body, 'ok');
});


// --- the language resources (issue #198) ---
//
// MESSAGES and the two ribbon files are the halves of the add-in's user-visible
// text; these checks keep them in step in both languages.

test('the two language dictionaries carry the same keys', () => {
  assert.deepStrictEqual(Object.keys(zhMessages).sort(), Object.keys(enMessages).sort());
});

test('every entry fills the same {name} placeholders in both languages', () => {
  const placeholders = (text) =>
    [...text.matchAll(/\{([a-z_]+)\}/g)].map((match) => match[1]).sort();
  for (const key of Object.keys(zhMessages)) {
    assert.deepStrictEqual(
      placeholders(zhMessages[key]),
      placeholders(enMessages[key]),
      `placeholder mismatch for ${key}`
    );
  }
});

test('every message key named in main.js exists in both dictionaries', () => {
  const prefixes = new Set(Object.keys(zhMessages).map((key) => key.split('.')[0]));
  const used = new Set();
  const pattern = /'([a-z][a-z0-9]*(?:\.[a-z0-9_]+)+)'/g;
  let match;
  while ((match = pattern.exec(source))) {
    if (prefixes.has(match[1].split('.')[0])) used.add(match[1]);
  }
  assert.ok(used.size > 30, 'the scan found the message keys in main.js');
  for (const key of used) {
    assert.ok(zhMessages[key] !== undefined, `no zh-CN entry for ${key}`);
    assert.ok(enMessages[key] !== undefined, `no en-US entry for ${key}`);
  }
});

// The two ribbon resources are one layout in two languages: stripping the three
// text attributes leaves them identical.

function ribbonMarkupWithoutText(markup) {
  return markup.replace(/(label|screentip|supertip)="[^"]*"/g, '$1=""');
}

const groupLabelKeys = {
  MathTypeRsInsertGroup: 'group.insert',
  MathTypeRsNumberingGroup: 'group.numbering',
  MathTypeRsEditGroup: 'group.edit',
  MathTypeRsDocumentGroup: 'group.document',
  MathTypeRsServiceGroup: 'group.service',
};

const buttonLabelKeys = {
  btnInsertInline: 'cmd.insert_inline',
  btnInsertDisplay: 'cmd.insert_display',
  btnInsertNumberedRight: 'cmd.insert_numbered_right',
  btnInsertNumberedLeft: 'cmd.insert_numbered_left',
  btnInsertChapterBreak: 'cmd.insert_chapter_break',
  btnInsertSectionBreak: 'cmd.insert_section_break',
  btnModifyBreak: 'cmd.modify_break',
  btnCrossReference: 'cmd.cross_reference',
  btnNumberEquations: 'cmd.number_equations',
  btnEditEquation: 'cmd.edit_equation',
  btnCopyEquation: 'cmd.copy_equation',
  btnLatexToEquation: 'cmd.latex_to_equation',
  btnEquationToLatex: 'cmd.equation_to_latex',
  btnToggleTex: 'cmd.toggle_tex',
  btnExportPng: 'cmd.export_png',
  btnFormatEquations: 'cmd.format_equations',
  btnBatchConvert: 'cmd.batch_convert',
  btnExportHtml: 'cmd.export_html',
  btnCheckBridge: 'cmd.check_bridge',
};

test('the two ribbon resources share one structure and differ only in text', () => {
  assert.notStrictEqual(ribbon, ribbonEn, 'the resources are not the same text');
  assert.strictEqual(
    ribbonMarkupWithoutText(ribbon),
    ribbonMarkupWithoutText(ribbonEn),
    'the resources differ beyond label, screentip and supertip'
  );
});

test('ribbon labels are the message entries of their own language', () => {
  const check = (markup, dictionary) => {
    for (const group of ribbonGroups(markup)) {
      const key = groupLabelKeys[group.attrs.id];
      assert.ok(key, `no message key mapped for group ${group.attrs.id}`);
      assert.strictEqual(group.attrs.label, dictionary[key]);
      for (const button of group.buttons) {
        const buttonKey = buttonLabelKeys[button.id];
        assert.ok(buttonKey, `no message key mapped for button ${button.id}`);
        assert.strictEqual(button.label, dictionary[buttonKey]);
      }
    }
  };
  check(ribbon, zhMessages);
  check(ribbonEn, enMessages);
  for (const group of ribbonGroups(ribbonEn)) {
    for (const button of group.buttons) {
      for (const attr of ['label', 'screentip', 'supertip']) {
        assert.ok(!/[\u4e00-\u9fff]/.test(button[attr]), `${button.id} keeps Chinese in its ${attr}`);
      }
    }
  }
});

test('addinLanguage follows the browser language when the placeholder is left', () => {
  const cases = {
    'zh-CN': 'zh-CN',
    'zh-TW': 'zh-CN',
    zh: 'zh-CN',
    'en-US': 'en-US',
    'ja-JP': 'en-US',
  };
  for (const [given, expected] of Object.entries(cases)) {
    const context = load(makeHost(), () => ({ status: 200, body: 'ok' }));
    context.navigator = { language: given };
    assert.strictEqual(context.addinLanguage(), expected, `navigator.language ${given}`);
  }
});

test('addinLanguage trusts the stamped placeholder over the browser language', () => {
  const stamped = source.replace("'__MATHTYPE_RS_LANGUAGE__'", "'en-US'");
  const context = load(makeHost(), () => ({ status: 200, body: 'ok' }), stamped);
  assert.strictEqual(context.addinLanguage(), 'en-US');
});

test('a context without a navigator answers English', () => {
  const context = {};
  vm.runInNewContext(source, context);
  assert.strictEqual(context.addinLanguage(), 'en-US');
  assert.strictEqual(context.t('cmd.insert_inline'), 'Inline Equation');
});

test('t() answers the English texts under an English browser language', () => {
  const context = load(makeHost(), () => ({ status: 200, body: 'ok' }));
  context.navigator = { language: 'en-US' };
  assert.strictEqual(context.t('cmd.modify_break'), 'Modify Chapter/Section Break…');
  assert.strictEqual(
    context.t('msg.save_before_crossref'),
    'Save the document before running Cross-reference.'
  );
  assert.strictEqual(
    context.t('error.bridge_unreachable', { base: 'http://127.0.0.1:8760' }),
    'Cannot reach the local conversion service at http://127.0.0.1:8760.'
  );
  assert.strictEqual(
    context.t('msg.save_before_action', { action: context.t('act.insert_break') }),
    'The document has unsaved changes (a document opened in compatibility mode is marked this way too).\n' +
      'Save the document (Ctrl+S) before inserting a numbering reset paragraph.\n' +
      'If it is still marked unsaved after saving, save a copy as a Word document (.docx) and try again.'
  );
});

test('t() answers the Chinese texts under the default test navigator', () => {
  const context = load(makeHost(), () => ({ status: 200, body: 'ok' }));
  assert.strictEqual(context.t('cmd.insert_inline'), '内联公式');
  assert.strictEqual(
    context.t('error.bridge_unreachable', { base: 'http://127.0.0.1:8760' }),
    '无法连接本地转换服务 http://127.0.0.1:8760。'
  );
});

test('a missing key answers the key itself instead of empty text', () => {
  const context = load(makeHost(), () => ({ status: 200, body: 'ok' }));
  assert.strictEqual(context.t('msg.no_such_key'), 'msg.no_such_key');
});
