// Behaviour checks for main.js that need no WPS: the host is a stub, the bridge
// is a scripted XMLHttpRequest. Run with `node --test apps/wps-addin/main.test.js`.

const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, 'main.js'), 'utf8');

// A host whose document records whether it was closed when the bridge request
// was sent, so the test can tell "close before write" from "write while open".
function makeHost() {
  const state = {
    closed: false,
    reopened: 0,
    alerts: [],
    confirmed: 0,
    objectizeSawClosed: null,
  };
  const doc = {
    FullName: 'C:\\docs\\locked.docx',
    Path: 'C:\\docs',
    Saved: false,
    Paragraphs: {
      Count: 1,
      Item() {
        return { Range: { Start: 0 } };
      },
    },
    Close() {
      state.closed = true;
    },
  };
  const app = {
    DisplayAlerts: 1,
    ActiveDocument: doc,
    Selection: {
      Text: 'x',
      Paragraphs: {
        Item() {
          return { Range: { Start: 0 } };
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
