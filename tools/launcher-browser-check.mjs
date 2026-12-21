// Local browser regression check for the launcher home (wait-for-Connect:
// the saved form fills in and waits; nothing connects until the user acts).
//
// Run: `node tools/launcher-browser-check.mjs` (plain node, no new npm
// dependency). Serves the built `tauri/dist` bundle over node:http on an
// ephemeral 127.0.0.1 port, drives it with Playwright Chromium, and mocks
// the Tauri IPC bridge. Prints one PASS line per scenario; exits non-zero
// on any failure. This is a local check, not part of CI.
//
// Playwright loads from `PLAYWRIGHT_MODULE` (a filesystem path) when set,
// otherwise from the `playwright` package. Chromium uses `CHROMIUM_PATH`
// when set, otherwise Playwright's default executable.
import { createServer } from 'node:http';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { extname } from 'node:path';
import { pathToFileURL } from 'node:url';

let playwright = null;
if (process.env.PLAYWRIGHT_MODULE) {
  try {
    playwright = await import(pathToFileURL(process.env.PLAYWRIGHT_MODULE).href);
  } catch {
    playwright = null;
  }
} else {
  try {
    playwright = await import('playwright');
  } catch {
    playwright = null;
  }
}
if (!playwright) {
  console.error('Playwright not found: set PLAYWRIGHT_MODULE to the playwright module path or install the playwright package.');
  process.exit(2);
}
const DIST = new URL('../tauri/dist/', import.meta.url);

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.json': 'application/json; charset=utf-8',
  '.ico': 'image/x-icon',
};

async function serveDist() {
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url ?? '/', 'http://127.0.0.1');
      let pathname = decodeURIComponent(url.pathname);
      if (pathname.endsWith('/')) pathname += 'index.html';
      const file = new URL(`.${pathname}`, DIST);
      const body = await readFile(file);
      res.writeHead(200, { 'content-type': TYPES[extname(pathname)] ?? 'application/octet-stream' });
      res.end(body);
    } catch {
      res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
      res.end('not found');
    }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return server;
}

// Builds the mock `window.__TAURI__.core.invoke` for one scenario. Every
// call is recorded on `window.__CALLS__` for the assertions to read back.
function mockIpc(saved, connect) {
  const connectBody = connect.mode === 'pending'
    ? 'await new Promise(() => {});'
    : `await new Promise((r) => setTimeout(r, ${connect.delay})); throw new Error(${JSON.stringify(connect.message)});`;
  return `
window.__CALLS__ = [];
window.__TAURI__ = { core: { invoke: async (cmd, args) => {
  window.__CALLS__.push({ cmd, args });
  if (cmd === 'saved_server') return ${JSON.stringify(saved)};
  if (cmd === 'connect') { ${connectBody} }
  if (cmd === 'forget_saved') return undefined;
  throw new Error('unexpected command ' + cmd);
} } };`;
}

async function connectCalls(page) {
  const all = await page.evaluate(() => window.__CALLS__);
  return all.filter((call) => call.cmd === 'connect').map((call) => call.args);
}

async function savedConnectButton(page) {
  return page.evaluate(() => {
    const btns = [...document.querySelectorAll('button')];
    const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Connect' && b.getAttribute('type') !== 'submit');
    return btn ? { found: true, focused: document.activeElement === btn } : { found: false, focused: false };
  });
}

async function clickSavedConnect(page) {
  await page.evaluate(() => {
    const btns = [...document.querySelectorAll('button')];
    const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Connect' && b.getAttribute('type') !== 'submit');
    if (!btn) throw new Error('saved Connect button not found');
    btn.click();
  });
}

async function waitForConnectCount(page, count, timeout = 10000) {
  await page.waitForFunction(
    (n) => (window.__CALLS__ || []).filter((c) => c.cmd === 'connect').length === n,
    count,
    { timeout },
  );
}

const SSH_SAVED = {
  server: '',
  tunnel: {
    host: 'mlk-server',
    user: 'agent',
    key_path: '~/.ssh/id_ed25519',
    remote_port: 7317,
    ssh_port: 2222,
  },
};

const DIRECT_SAVED = { server: 'http://mlk-server:7317', tunnel: null };

// 1. Manual direct submit, connect rejects: the token field ends up focused
// with its text selected (B1: the focus runs after the non-busy commit).
async function scenario1(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'invalid token' }) });
    await page.goto(`${base}/index.html?manual=1`);
    await page.fill('#server', 'http://mlk-server:7317');
    await page.fill('#token', 'typed-token');
    await page.click('button[type="submit"]');
    await page.waitForFunction(
      () => document.querySelector('button[type="submit"]')?.textContent === 'Try again',
      undefined,
      { timeout: 10000 },
    );
    await page.waitForFunction(
      () => {
        const el = document.getElementById('token');
        return (
          !!el &&
          document.activeElement === el &&
          el.value.length > 0 &&
          el.selectionStart === 0 &&
          el.selectionEnd === el.value.length
        );
      },
      undefined,
      { timeout: 10000 },
    );
  } finally {
    await page.close();
  }
}

// 2. Saved SSH record: the form shows the SSH tab and host, nothing connects
// on its own within 1500 ms, and clicking Connect sends exactly one tunnel
// connect call built from the saved record.
async function scenario2(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await page.waitForFunction(
      (host) => document.getElementById('host')?.value === host,
      SSH_SAVED.tunnel.host,
      { timeout: 10000 },
    );
    const state = await page.evaluate(() => ({
      activeTab: document.querySelector('[role="tab"][data-state="active"]')?.textContent,
      host: document.getElementById('host')?.value,
      token: document.getElementById('token')?.value,
    }));
    assert.match(state.activeTab ?? '', /Through SSH/, 'SSH tab should be selected for the saved record');
    assert.equal(state.host, SSH_SAVED.tunnel.host, 'host field should show the saved host');
    assert.equal(state.token, '', 'token stays empty so Rust uses the keychain copy');
    await page.waitForTimeout(1500);
    assert.equal((await connectCalls(page)).length, 0, 'no connect call before the user acts');
    await clickSavedConnect(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after clicking Connect');
    assert.deepEqual(ipc[0], {
      server: '',
      token: '',
      remember: true,
      tunnel: { ...SSH_SAVED.tunnel },
    });
  } finally {
    await page.close();
  }
}

// 3. Saved direct record: the form shows the saved server, nothing connects
// on its own within 1500 ms, and clicking Connect sends exactly one connect
// call built from the saved record.
async function scenario3(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(DIRECT_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await page.waitForFunction(
      (server) => document.getElementById('server')?.value === server,
      DIRECT_SAVED.server,
      { timeout: 10000 },
    );
    const server = await page.evaluate(() => document.getElementById('server')?.value);
    assert.equal(server, DIRECT_SAVED.server, 'form should show the saved server');
    await page.waitForTimeout(1500);
    assert.equal((await connectCalls(page)).length, 0, 'no connect call before the user acts');
    await clickSavedConnect(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after clicking Connect');
    assert.deepEqual(ipc[0], {
      server: DIRECT_SAVED.server,
      token: '',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

// 4. Saved direct record: the Connect button has keyboard focus, so pressing
// Enter sends exactly one connect call built from the saved record.
async function scenario4(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(DIRECT_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await page.waitForFunction(
      (server) => document.getElementById('server')?.value === server,
      DIRECT_SAVED.server,
      { timeout: 10000 },
    );
    await page.waitForFunction(
      () => {
        const btns = [...document.querySelectorAll('button')];
        const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Connect' && b.getAttribute('type') !== 'submit');
        return !!btn && document.activeElement === btn;
      },
      undefined,
      { timeout: 10000 },
    );
    const focus = await savedConnectButton(page);
    assert.ok(focus.found && focus.focused, 'Connect button should have focus on the saved view');
    await page.keyboard.press('Enter');
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after pressing Enter');
    assert.deepEqual(ipc[0], {
      server: DIRECT_SAVED.server,
      token: '',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

const { chromium } = playwright;
const server = await serveDist();
const address = server.address();
const base = `http://127.0.0.1:${address.port}`;
assert.ok(![7317, 7417].includes(address.port), 'must not use the app ports');
const launchOpts = { headless: true, args: ['--no-sandbox'] };
if (process.env.CHROMIUM_PATH) launchOpts.executablePath = process.env.CHROMIUM_PATH;
const browser = await chromium.launch(launchOpts);
let failed = 0;
try {
  const scenarios = [
    ['scenario 1 (manual submit, rejected token focuses and selects the token field)', scenario1],
    ['scenario 2 (saved SSH waits, clicking Connect sends the tunnel record once)', scenario2],
    ['scenario 3 (saved direct waits, clicking Connect sends the saved server once)', scenario3],
    ['scenario 4 (saved view focuses Connect, Enter connects once)', scenario4],
  ];
  for (const [name, run] of scenarios) {
    try {
      await run(browser, base);
      console.log(`PASS ${name}`);
    } catch (err) {
      failed += 1;
      console.log(`FAIL ${name}: ${err.message}`);
    }
  }
} finally {
  await browser.close();
  server.close();
}
process.exit(failed === 0 ? 0 : 1);
