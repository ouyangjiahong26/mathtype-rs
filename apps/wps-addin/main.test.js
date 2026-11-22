// Behaviour checks for main.js that need no WPS: the host is a stub, the bridge
// is a scripted XMLHttpRequest. Run with `node --test apps/wps-addin/main.test.js`.

const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, 'main.js'), 'utf8');
const ribbon = fs.readFileSync(path.join(__dirname, 'ribbon.xml'), 'utf8');

function xmlAttributes(markup) {
  const attrs = {};
  const pattern = /([\w:-]+)="([^"]*)"/g;
  let match;
  while ((match = pattern.exec(markup))) attrs[match[1]] = match[2];
  return attrs;
}

function ribbonGroups() {
  const groups = [];
  const groupPattern = /<group\b([^>]*)>([\s\S]*?)<\/group>/g;
  let group;
  while ((group = groupPattern.exec(ribbon))) {
    const buttons = [];
    const buttonPattern = /<button\b([^>]*?)\/>/g;
    let button;
    while ((button = buttonPattern.exec(group[2]))) buttons.push(xmlAttributes(button[1]));
    groups.push({ attrs: xmlAttributes(group[1]), buttons });
  }
  return groups;
}

// A host whose document records whether it was closed when the bridge request
// was sent, so the test can tell "close before write" from "write while open".
function makeHost() {
  const state = {
    closed: false,
    reopened: 0,
    alerts: [],
    confirmed: 0,
    objectizeSawClosed: null,
    activateSawClosed: null,
    requests: [],
    paragraphs: [{ Range: { Start: 0 } }],
  };
  const equationShape = {
    OLEFormat: { ProgID: 'Equation.DSMT4' },
    Range: { Start: 5 },
  };
  const doc = {
    FullName: 'C:\\docs\\locked.docx',
    Path: 'C:\\docs',
    Saved: false,
    Paragraphs: {
      get Count() {
        return state.paragraphs.length;
      },
      Item(index) {
        return state.paragraphs[index - 1];
      },
    },
    InlineShapes: {
      Count: 1,
      Item() {
        return equationShape;
      },
    },
    Close() {
      state.closed = true;
    },
  };
  const lastParagraph = () => state.paragraphs[state.paragraphs.length - 1];
  const app = {
    DisplayAlerts: 1,
    ActiveDocument: doc,
    Selection: {
      Text: 'x',
      Paragraphs: {
        Item() {
          return lastParagraph();
        },
      },
      InlineShapes: {
        Count: 1,
        Item() {
          return equationShape;
        },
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

function load(host, respond) {
  const context = {
    window: { Application: host.app },
    wps: host.wps,
    Application: host.app,
    console: { log() {}, error() {} },
    alert(message) {
      host.state.alerts.push(message);
    },
    setTimeout: (fn, ms) => setTimeout(fn, ms),
    XMLHttpRequest: class {
      open(method, url) {
        this.url = url;
      }
      setRequestHeader() {}
      send() {
        setImmediate(() => {
          const answer = respond(this.url);
          if (answer.network) {
            // A network failure fires readystatechange with status 0 before `error`.
            this.status = 0;
            this.responseText = '';
            this.readyState = 4;
            this.onreadystatechange();
            if (this.onerror) this.onerror();
            return;
          }
          this.status = answer.status;
          this.responseText = answer.body;
          this.readyState = 4;
          this.onreadystatechange();
        });
      }
    },
  };
  vm.runInNewContext(source, context);
  return context;
}

function fileWritesAreLocked(host, answer) {
  return (url) => {
    if (url.indexOf('/objectize') >= 0) {
      host.state.objectizeSawClosed = host.state.closed;
      return answer;
    }
    return { status: 200, body: '{"latex":"x+1"}' };
  };
}

test('closes the document before the bridge rewrites it, then reopens it', async () => {
  const host = makeHost();
  const context = load(host, fileWritesAreLocked(host, { status: 200, body: '{"ok":true}' }));
  context.insertEquationObject('inline');
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.objectizeSawClosed, true, 'the document is still open during /objectize');
  assert.strictEqual(host.state.reopened, 1, 'the document is reopened');
  assert.strictEqual(host.state.openedPath, 'C:\\docs\\locked.docx');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('reopens the document and reports a server error when the bridge returns 500', async () => {
  const host = makeHost();
  const context = load(
    host,
    fileWritesAreLocked(host, { status: 500, body: 'cannot write: os error 32' })
  );
  context.insertEquationObject('inline');
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.reopened, 1, 'the document is reopened after a failed write');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
  assert.match(host.state.alerts[0], /os error 32/);
  assert.doesNotMatch(host.state.alerts[0], /无法连接本地转换服务/);
});

test('reports an unreachable bridge when the request never gets a status', async () => {
  const host = makeHost();
  const context = load(host, fileWritesAreLocked(host, { network: true }));
  context.insertEquationObject('inline');
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.reopened, 1, 'the document is reopened after a failed write');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法连接本地转换服务/);
  assert.match(host.state.alerts[0], /mathtype-rs --serve 8760/);
});

test('tells the user which file to open when the document cannot be reopened after a failure', async () => {
  const host = makeHost();
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const context = load(
    host,
    fileWritesAreLocked(host, { status: 500, body: 'cannot write: os error 32' })
  );
  context.insertEquationObject('inline');
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.reopened, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /os error 32/);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.docx/);
  assert.match(host.state.alerts[0], /手动打开/);
});

test('keeps the document open when the unsaved-changes confirmation is declined', async () => {
  const host = makeHost();
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{"latex":"x+1"}' };
  });
  context.insertEquationObject('inline');
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.confirmed, 1);
  assert.strictEqual(requests, 0, 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
});

test('leaves the document open when the compose request fails', async () => {
  const host = makeHost();
  const context = load(host, (url) => {
    if (url.indexOf('/compose') >= 0) return { status: 503, body: 'editor unavailable' };
    return { status: 200, body: '{"latex":"x+1"}' };
  });
  context.insertEquationObject('inline');
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));

  assert.strictEqual(host.state.closed, false, 'the document was never closed');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
  assert.match(host.state.alerts[0], /editor unavailable/);
});

// The break commands write the reset paragraph at the file level, like the insert
// commands: the host cannot keep a paragraph the add-in typed once the next bridge
// write closes the document, so the bridge writes it and the document is reopened.

function recordRequests(host) {
  return (url) => {
    host.state.requests.push(url);
    return { status: 200, body: '{"ok":true,"index":1}' };
  };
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
  assert.strictEqual(host.state.requests.length, 1);
  assert.match(
    host.state.requests[0],
    /\/break\?kind=chapter&para=1&path=C%3A%5Cdocs%5Clocked\.docx&out=C%3A%5Cdocs%5Clocked\.docx/
  );
  assert.deepStrictEqual(host.state.alerts, []);
});

test('sends the section kind for the section break', async () => {
  const host = makeHost();
  const context = load(host, recordRequests(host));
  context.OnInsertSectionBreak({});
  await flush();

  assert.strictEqual(host.state.requests.length, 1);
  assert.match(host.state.requests[0], /\/break\?kind=section&/);
  assert.strictEqual(host.state.reopened, 1);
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

test('keeps the document open when the break confirmation is declined', async () => {
  const host = makeHost();
  host.wps.confirm = () => {
    host.state.confirmed += 1;
    return false;
  };
  const context = load(host, recordRequests(host));
  context.OnInsertChapterBreak({});
  await flush();

  assert.strictEqual(host.state.confirmed, 1);
  assert.deepStrictEqual(host.state.requests, [], 'no bridge request was sent');
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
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

// The activation path hands the object to the desktop editor through the bridge
// and the bridge rewrites the docx on disk, so the host must not hold the file
// open for the whole session.

function activateResponder(host, answer) {
  return (url) => {
    if (url.indexOf('/activate') >= 0) {
      host.state.activateSawClosed = host.state.closed;
      return answer;
    }
    return { status: 200, body: '{"ok":true}' };
  };
}

async function flush() {
  for (let i = 0; i < 4; i++) await new Promise((resolve) => setImmediate(resolve));
}

test('closes the document before /activate and reopens it after the edit', async () => {
  const host = makeHost();
  const context = load(host, activateResponder(host, { status: 200, body: '{"ok":true}' }));
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.activateSawClosed, true, 'the document is still open during /activate');
  assert.strictEqual(host.state.reopened, 1, 'the document is reopened');
  assert.strictEqual(host.state.openedPath, 'C:\\docs\\locked.docx');
  assert.deepStrictEqual(host.state.alerts, []);
});

test('reopens the document without a message when the editing session is cancelled', async () => {
  const host = makeHost();
  const context = load(host, activateResponder(host, { status: 200, body: '{"cancelled":true}' }));
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.reopened, 1, 'the document is reopened unchanged');
  assert.deepStrictEqual(host.state.alerts, [], 'a cancellation is not an error');
});

test('reopens the document and reports a badly exited editor', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 500, body: 'the editor exited with exit status: 1; nothing was changed' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /服务器错误/);
  assert.match(host.state.alerts[0], /nothing was changed/);
});

test('reopens the document and reports the bridge body when the write fails', async () => {
  const host = makeHost();
  const context = load(
    host,
    activateResponder(host, { status: 500, body: 'cannot write C:\\docs\\locked.docx: os error 32' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.activateSawClosed, true);
  assert.strictEqual(host.state.reopened, 1);
  assert.match(host.state.alerts[0], /os error 32/);
  assert.doesNotMatch(host.state.alerts[0], /无法连接本地转换服务/);
});

test('reopens the document and reports an unreachable bridge after /activate', async () => {
  const host = makeHost();
  const context = load(host, activateResponder(host, { network: true }));
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.reopened, 1);
  assert.match(host.state.alerts[0], /无法连接本地转换服务/);
  assert.match(host.state.alerts[0], /mathtype-rs --serve 8760/);
});

test('tells the user which file to open when the document cannot be reopened after an edit', async () => {
  const host = makeHost();
  host.app.Documents.Open = () => {
    throw new Error('cannot reopen');
  };
  const context = load(
    host,
    activateResponder(host, { status: 500, body: 'the editor could not be started: gone' })
  );
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(host.state.reopened, 0);
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /gone/);
  assert.match(host.state.alerts[0], /C:\\docs\\locked\.docx/);
  assert.match(host.state.alerts[0], /手动打开/);
});

test('keeps the document open when the edit confirmation is declined', async () => {
  const host = makeHost();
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
  assert.strictEqual(host.state.closed, false, 'the document was never closed');
});

test('does not call the bridge when the document cannot be closed', async () => {
  const host = makeHost();
  host.app.ActiveDocument.Close = () => {
    throw new Error('cannot close');
  };
  let requests = 0;
  const context = load(host, () => {
    requests += 1;
    return { status: 200, body: '{"ok":true}' };
  });
  context.activateEquationObject(host.app, 1);
  await flush();

  assert.strictEqual(requests, 0, 'no bridge request was sent');
  assert.strictEqual(host.state.alerts.length, 1);
  assert.match(host.state.alerts[0], /无法关闭文档/);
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

test('closes the document only after the double-click event has returned', async () => {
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

  assert.strictEqual(host.state.activateSawClosed, true, 'the document is closed once the event has returned');
  assert.strictEqual(host.state.reopened, 1);
});

// The ribbon is the add-in's UI contract: WPS reads it once per start-up and
// dispatches each button by the callback name written here.

test('the ribbon lays out five task groups in MathType order', () => {
  const layout = ribbonGroups().map((group) => [group.attrs.label, group.buttons.length]);
  assert.deepStrictEqual(layout, [
    ['插入公式', 4],
    ['编号', 4],
    ['编辑与转换', 4],
    ['文档', 2],
    ['服务', 1],
  ]);
});

test('numbering commands live in the numbering group', () => {
  const groups = ribbonGroups();
  const labels = (label) => groups.find((group) => group.attrs.label === label).buttons.map((b) => b.label);
  assert.deepStrictEqual(labels('编号'), ['下一章', '下一节', '交叉引用', '公式编号设置']);
  assert.deepStrictEqual(labels('文档'), ['批量转换…', '导出网页']);
});

test('every ribbon button names its action, icon and tooltips', () => {
  const buttons = ribbonGroups().flatMap((group) => group.buttons);
  const ids = buttons.map((button) => button.id);
  assert.strictEqual(new Set(ids).size, ids.length, 'button ids are unique');
  for (const button of buttons) {
    for (const attr of ['label', 'screentip', 'supertip', 'getImage', 'onAction']) {
      assert.ok(button[attr], `${button.id} has no ${attr}`);
    }
  }
});

test('the ribbon uses both ribbon button sizes', () => {
  const buttons = ribbonGroups().flatMap((group) => group.buttons);
  assert.ok(buttons.some((button) => button.size === 'large'), 'no large button');
  assert.ok(buttons.some((button) => !button.size), 'no normal-size button');
});

test('the chapter and section buttons reserve their #131 callbacks', () => {
  const buttons = ribbonGroups().flatMap((group) => group.buttons);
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
  'cross_reference.png',
  'numbering_settings.png',
  'edit_equation.png',
  'copy_equation.png',
  'to_latex.png',
  'export_png.png',
  'batch_convert.png',
  'export_html.png',
  'check_bridge.png',
].map((name) => `images/${name}`);

test('every ribbon button resolves to a 32x32 icon file', () => {
  const context = {};
  vm.runInNewContext(source, context);
  const used = [];
  for (const button of ribbonGroups().flatMap((group) => group.buttons)) {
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
