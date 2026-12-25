// Local browser regression check for the launcher home (wait-for-Connect:
// nothing connects until the user acts).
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
const tauriConfig = JSON.parse(await readFile(new URL('../tauri/tauri.conf.json', import.meta.url), 'utf8'));
const CSP = tauriConfig.app.security.csp;
assert.ok(typeof CSP === 'string' && CSP.length > 0, 'Tauri CSP must be configured');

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
    res.setHeader('Content-Security-Policy', CSP);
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
  // The real Tauri bridge rejects `connect` with the Rust error string
  // itself, so the mock throws the plain message (not an Error object,
  // which would stringify with an "Error: " prefix the app never sees).
  const connectBody = connect.mode === 'pending'
    ? 'await new Promise(() => {});'
    : `await new Promise((r) => setTimeout(r, ${connect.delay})); throw ${JSON.stringify(connect.message)};`;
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

async function waitForHeading(page, text, timeout = 10000) {
  await page.waitForFunction(
    (t) => document.querySelector('.launcher-panel h1')?.textContent === t,
    text,
    { timeout },
  );
}

async function clickContinue(page) {
  await page.evaluate(() => {
    const btns = [...document.querySelectorAll('.launcher-panel button[type="submit"]')];
    const btn = btns.find((b) => /^(Continue|Connect|Try again)/.test((b.textContent ?? '').trim()));
    if (!btn) throw new Error('Continue/Connect/Try again button not found');
    btn.click();
  });
}

async function clickBack(page) {
  await page.evaluate(() => {
    const btns = [...document.querySelectorAll('.launcher-panel button')];
    const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Back');
    if (!btn) throw new Error('Back button not found');
    btn.click();
  });
}

// Waits until the panel's submit (Continue/Connect/Try again) is enabled,
// so an evaluate-click after ticking a gating checkbox cannot race React's
// re-render and land on a still-disabled button.
async function waitForSubmitEnabled(page, timeout = 10000) {
  await page.waitForFunction(
    () => {
      const btn = document.querySelector('.launcher-panel button[type="submit"]');
      return !!btn && !btn.disabled;
    },
    undefined,
    { timeout },
  );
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
const LOCAL_SAVED = { server: 'http://127.0.0.1:7317', tunnel: null };

// 1. Choice step: the question shows with "This computer" preselected,
// opening the page makes zero connect calls, and double-clicking Continue
// still sends exactly one This-computer request.
async function scenario1(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    assert.ok(await page.locator('.launcher-mark').evaluate((image) => image.naturalWidth > 0), 'landing logo loads under the app CSP');
    const state = await page.evaluate(() => ({
      group: !!document.querySelector('[role="radiogroup"]'),
      radios: [...document.querySelectorAll('input[name="place"]')].map((el) => ({
        value: el.value,
        checked: el.checked,
        labelled: !!el.closest('label')?.textContent?.trim(),
      })),
      submit: document.querySelector('.launcher-panel button[type="submit"]')?.textContent?.trim(),
    }));
    assert.ok(state.group, 'choice is announced as a radio group');
    assert.deepEqual(
      state.radios.map((r) => r.value).sort(),
      ['local', 'private', 'ssh'],
      'choice offers This computer, Server over SSH and Server on my private network',
    );
    const labels = await page.evaluate(() =>
      [...document.querySelectorAll('.launcher-choice')].map((el) => el.textContent ?? ''),
    );
    assert.ok(
      labels.some((t) => t.includes('Server on my private network') && t.includes('Tailscale, WireGuard or a company VPN.')),
      'the private-network choice is last with its VPN description',
    );
    assert.ok(state.radios.every((r) => r.labelled), 'every radio has a label');
    assert.equal(
      state.radios.find((r) => r.checked)?.value,
      'local',
      'This computer is preselected',
    );
    assert.equal(state.submit, 'Continue', 'choice ends in a Continue button');
    assert.ok(
      !await page.evaluate(() => !!document.getElementById('server')),
      'no free address field is offered',
    );
    await page.waitForTimeout(1500);
    assert.equal((await connectCalls(page)).length, 0, 'no connect call before the user acts');
    await page.evaluate(() => {
      const btn = document.querySelector('.launcher-panel button[type="submit"]');
      btn.click();
      btn.click();
    });
    await waitForConnectCount(page, 1);
    await page.waitForTimeout(300);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'double click still sends exactly one connect call');
    assert.deepEqual(ipc[0], {
      server: 'http://127.0.0.1:7317',
      token: '',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

// 2. This computer, token rejected: the retry step shows the error with an
// empty focused token field, and Try again sends the typed token.
async function scenario2(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'The token was rejected' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await clickContinue(page);
    await waitForHeading(page, 'This computer needs an access token');
    await page.waitForFunction(
      () => {
        const el = document.getElementById('token');
        return !!el && document.activeElement === el && el.value === '';
      },
      undefined,
      { timeout: 10000 },
    );
    const ipc1 = await connectCalls(page);
    assert.equal(ipc1.length, 1, 'Continue sends exactly one connect call');
    assert.deepEqual(ipc1[0], {
      server: 'http://127.0.0.1:7317',
      token: '',
      remember: true,
      tunnel: null,
    });
    await page.fill('#token', 'typed-token');
    await clickContinue(page);
    await waitForConnectCount(page, 2);
    const ipc2 = await connectCalls(page);
    assert.deepEqual(ipc2[1], {
      server: 'http://127.0.0.1:7317',
      token: 'typed-token',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

// 3. Choosing Server over SSH opens the form with zero connect calls; the
// advanced fields sit closed in "Advanced" with today's defaults; Connect
// sends the same tunnel request as before.
async function scenario3(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'no route to host' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    assert.equal((await connectCalls(page)).length, 0, 'Continue to the SSH form makes no connect call');
    const form = await page.evaluate(() => ({
      server: document.getElementById('host')?.value,
      serverPlaceholder: document.getElementById('host')?.placeholder,
      user: document.getElementById('user')?.value,
      token: document.getElementById('token')?.value,
      key: document.getElementById('key')?.value,
      rport: document.getElementById('rport')?.value,
      sport: document.getElementById('sport')?.value,
      advancedOpen: document.querySelector('details.launcher-advanced')?.open,
      advancedName: document.querySelector('details.launcher-advanced > summary')?.textContent?.trim(),
    }));
    assert.equal(form.server, '', 'Server starts empty');
    assert.equal(form.serverPlaceholder, 'for example mlk-server', 'the Server example cannot look like a value');
    assert.equal(form.token, '', 'token starts empty');
    assert.equal(form.key, '', 'key file starts empty');
    assert.equal(form.rport, '7317', 'server port keeps today\u2019s default');
    assert.equal(form.sport, '22', 'SSH port keeps today\u2019s default');
    assert.equal(form.advancedOpen, false, 'Advanced starts closed');
    assert.equal(form.advancedName, 'Advanced', 'advanced fields sit under Advanced');
    await page.fill('#host', 'mlk-server');
    await page.fill('#user', 'agent');
    await page.fill('#token', 'typed-token');
    await clickContinue(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after Connect');
    assert.deepEqual(ipc[0], {
      server: '',
      token: 'typed-token',
      remember: true,
      tunnel: {
        host: 'mlk-server',
        user: 'agent',
        key_path: null,
        remote_port: 7317,
        ssh_port: 22,
      },
    });
  } finally {
    await page.close();
  }
}

// 4. Back from the SSH form returns to the choice, keeps what was typed,
// and the whole round trip makes zero connect calls.
async function scenario4(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    await page.fill('#host', 'mlk-server');
    await page.fill('#user', 'agent');
    await page.fill('#token', 'typed-token');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    assert.equal((await connectCalls(page)).length, 0, 'opening the form and Back make no connect call');
    const checked = await page.evaluate(
      () => document.querySelector('input[name="place"]:checked')?.value,
    );
    assert.equal(checked, 'ssh', 'the SSH choice is kept');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    const kept = await page.evaluate(() => ({
      host: document.getElementById('host')?.value,
      user: document.getElementById('user')?.value,
      token: document.getElementById('token')?.value,
    }));
    assert.deepEqual(kept, { host: 'mlk-server', user: 'agent', token: 'typed-token' }, 'typed values are kept');
    assert.equal((await connectCalls(page)).length, 0, 'still no connect call');
  } finally {
    await page.close();
  }
}

// 5. Keyboard: the choice is a radio group; arrow keys move between the
// options and opening the SSH form that way makes no connect call.
async function scenario5(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.focus('input[name="place"][value="local"]');
    await page.keyboard.press('ArrowDown');
    const checked = await page.evaluate(
      () => document.querySelector('input[name="place"]:checked')?.value,
    );
    assert.equal(checked, 'ssh', 'arrow keys move between the radio options');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    assert.equal((await connectCalls(page)).length, 0, 'keyboard path to the SSH form makes no connect call');
  } finally {
    await page.close();
  }
}

// 6. Saved SSH record: the welcome-back card shows the SSH subtitle, nothing
// connects on its own within 1500 ms, and clicking Connect sends exactly one
// tunnel connect call built from the saved record.
async function scenario6(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    const card = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /agent@mlk-server/, 'card shows the saved user@host');
    assert.match(card, /via SSH, port 7317/, 'card shows the SSH subtitle');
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

// 7. Saved plain address: the card says it is private-network only, and
// clicking Connect still connects from that record so nobody loses access.
async function scenario7(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(DIRECT_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    const card = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /http:\/\/mlk-server:7317/, 'card shows the saved server');
    assert.match(card, /private network only, such as Tailscale/, 'card says the address is private-network only');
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

// 8. Saved This-computer record: the card says "this computer", and
// clicking Connect sends the loopback request.
async function scenario8(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(LOCAL_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    const card = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /this computer/, 'card says this computer');
    await clickSavedConnect(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.deepEqual(ipc[0], {
      server: 'http://127.0.0.1:7317',
      token: '',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

// 9. Saved view: the Connect button has keyboard focus, so pressing Enter
// sends exactly one connect call built from the saved record.
async function scenario9(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(DIRECT_SAVED, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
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

// 10. Saved connection, token rejected: the card shows the error with a
// focused token field, and Try again retries that same record with the
// typed token.
async function scenario10(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'reject', delay: 200, message: 'The token was rejected' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    await clickSavedConnect(page);
    await page.waitForFunction(
      () => {
        const el = document.getElementById('saved-token');
        return !!el && document.activeElement === el;
      },
      undefined,
      { timeout: 10000 },
    );
    const card = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /The token was rejected/, 'the error is shown on the card');
    assert.match(card, /Try again/, 'a retry is offered');
    const ipc1 = await connectCalls(page);
    assert.equal(ipc1.length, 1, 'card Connect sends exactly one connect call');
    assert.deepEqual(ipc1[0], {
      server: '',
      token: '',
      remember: true,
      tunnel: { ...SSH_SAVED.tunnel },
    });
    await page.fill('#saved-token', 'typed-token');
    await page.evaluate(() => {
      const btns = [...document.querySelectorAll('.launcher-panel button[type="submit"]')];
      const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Try again');
      if (!btn) throw new Error('Try again button not found');
      btn.click();
    });
    await waitForConnectCount(page, 2);
    const ipc2 = await connectCalls(page);
    assert.deepEqual(ipc2[1], {
      server: '',
      token: 'typed-token',
      remember: true,
      tunnel: { ...SSH_SAVED.tunnel },
    });
  } finally {
    await page.close();
  }
}

// 11. "Use another connection" opens the choice above a zero-call page, and
// a slow saved_server lookup never overwrites what the user already chose.
async function scenario11(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({
      content: `
window.__CALLS__ = [];
window.__TAURI__ = { core: { invoke: async (cmd, args) => {
  window.__CALLS__.push({ cmd, args });
  if (cmd === 'saved_server') {
    await new Promise((r) => setTimeout(r, 2500));
    return ${JSON.stringify(SSH_SAVED)};
  }
  if (cmd === 'connect') { await new Promise(() => {}); }
  if (cmd === 'forget_saved') return undefined;
  throw new Error('unexpected command ' + cmd);
} } };`,
    });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    await page.fill('#host', 'typed-host');
    // The slow lookup resolves here; the typed choice and host must survive.
    await page.waitForTimeout(3000);
    const state = await page.evaluate(() => ({
      heading: document.querySelector('.launcher-panel h1')?.textContent,
      host: document.getElementById('host')?.value,
    }));
    assert.equal(state.heading, 'Connect to your server', 'slow lookup does not kick the user off the SSH form');
    assert.equal(state.host, 'typed-host', 'slow lookup does not overwrite typed values');
    assert.equal((await connectCalls(page)).length, 0, 'no connect call');
  } finally {
    await page.close();
  }
  const again = await browser.newPage();
  try {
    await again.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'pending' }) });
    await again.goto(`${base}/index.html`);
    await waitForHeading(again, 'Welcome back');
    await again.evaluate(() => {
      const btns = [...document.querySelectorAll('.launcher-panel button')];
      const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Use another connection');
      if (!btn) throw new Error('Use another connection button not found');
      btn.click();
    });
    await waitForHeading(again, 'Where do your projects live?');
    assert.equal((await connectCalls(again)).length, 0, 'opening the choice makes no connect call');
  } finally {
    await again.close();
  }
}

// 12. Layout: at every supported size, dark and light, the page never
// scrolls sideways and Continue stays reachable.
const LAYOUT_CASES = [
  { width: 1100, height: 720 },
  { width: 860, height: 600 },
  { width: 400, height: 720 },
];

async function scenarioLayout(browser, base) {
  for (const size of LAYOUT_CASES) {
    for (const theme of [null, 'light']) {
      const label = `${size.width}x${size.height}${theme ? ` (${theme})` : ''}`;
      const context = await browser.newContext({
        viewport: { width: size.width, height: size.height },
        reducedMotion: 'reduce',
      });
      const page = await context.newPage();
      try {
        const init = mockIpc(null, { mode: 'pending' })
          + (theme ? `\nwindow.__THEME__ = ${JSON.stringify(theme)};` : '');
        await page.addInitScript({ content: init });
        await page.goto(`${base}/index.html`);
        await waitForHeading(page, 'Where do your projects live?');
        if (theme) {
          await page.evaluate(() => document.documentElement.setAttribute('data-theme', window.__THEME__));
        }
        await page.waitForTimeout(400);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        assert.ok(overflow <= 1, `${label}: page overflows horizontally by ${overflow}px`);
        const reachable = await page.evaluate(() => {
          const btn = document.querySelector('.launcher-panel button[type="submit"]');
          if (!btn || btn.disabled) return { ok: false, why: 'Continue missing or disabled' };
          btn.scrollIntoView({ block: 'nearest' });
          const r = btn.getBoundingClientRect();
          const vw = document.documentElement.clientWidth;
          const vh = document.documentElement.clientHeight;
          const inView = r.width > 0 && r.left >= 0 && r.right <= vw + 1 && r.top >= 0 && r.bottom <= vh + 1;
          return { ok: inView, why: inView ? '' : `rect ${JSON.stringify(r)} vs ${vw}x${vh}` };
        });
        assert.ok(reachable.ok, `${label}: Continue is reachable (${reachable.why})`);
      } finally {
        await page.close();
        await context.close();
      }
    }
  }
}

// 13. Fleet geometry (B1): at every supported size, with reduced motion and
// with the macOS inset, no agent node or label may overlap the brand, the
// headline or the line under it. Label positions are recorded by wrapping
// CanvasRenderingContext2D.prototype.fillText; the canvas draws in CSS
// pixels from the section's top-left, so page positions are the canvas rect
// origin plus the recorded point. Labels use textAlign center with
// textBaseline top, and each worker node sits 9px above its label.
const WORKER_NAMES = [
  'codex', 'agy', 'pi', 'opencode', 'codebuddy', 'kilocode', 'muse',
  'goose', 'kimi', 'qwen', 'cline', 'copilot', 'aider', 'dsh', 'omp',
];

const GEOMETRY_CASES = [
  { width: 1100, height: 720, platform: null },
  { width: 1000, height: 640, platform: null },
  { width: 900, height: 600, platform: null },
  { width: 860, height: 600, platform: null },
  { width: 640, height: 600, platform: null },
  { width: 400, height: 720, platform: null },
  { width: 1100, height: 720, platform: 'macos' },
  { width: 900, height: 600, platform: 'macos' },
];

function geometryInitScript() {
  return `
window.__LABELS__ = [];
(function () {
  const proto = window.CanvasRenderingContext2D && window.CanvasRenderingContext2D.prototype;
  if (!proto || proto.__fleetWrapped) return;
  proto.__fleetWrapped = true;
  const orig = proto.fillText;
  proto.fillText = function (text, x, y) {
    try {
      let width = 0;
      try { width = this.measureText(text).width; } catch {}
      window.__LABELS__.push({ text: String(text), x, y, width });
    } catch {}
    return orig.apply(this, arguments);
  };
})();`;
}

function rectsOverlap(a, b) {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

async function scenarioGeometry(browser, base) {
  for (const size of GEOMETRY_CASES) {
    const label = `${size.width}x${size.height}${size.platform ? ` (${size.platform})` : ''}`;
    const context = await browser.newContext({
      viewport: { width: size.width, height: size.height },
      reducedMotion: 'reduce',
    });
    const page = await context.newPage();
    try {
      const init = mockIpc(null, { mode: 'pending' })
        + (size.platform ? `\nwindow.__OA2M__ = { platform: ${JSON.stringify(size.platform)} };` : '')
        + `\n${geometryInitScript()}`;
      await page.addInitScript({ content: init });
      await page.goto(`${base}/index.html`);
      await waitForHeading(page, 'Where do your projects live?');
      await page.waitForSelector('canvas.fleet-canvas', undefined, { timeout: 10000 });
      await page.waitForTimeout(800);
      const state = await page.evaluate(() => {
        const rect = (el) => {
          const r = el.getBoundingClientRect();
          return { x: r.x, y: r.y, w: r.width, h: r.height };
        };
        return {
          labels: window.__LABELS__,
          canvas: rect(document.querySelector('canvas.fleet-canvas')),
          brand: rect(document.querySelector('.launcher-brand')),
          pitch: rect(document.querySelector('.launcher-pitch')),
        };
      });
      assert.ok(state.labels.length > 0, `${label}: expected fleet labels to be drawn`);
      for (const name of WORKER_NAMES) {
        assert.ok(
          state.labels.some((entry) => entry.text === name),
          `${label}: expected the ${name} label to be drawn`,
        );
      }
      for (const entry of state.labels) {
        const pageX = state.canvas.x + entry.x;
        const pageY = state.canvas.y + entry.y;
        const half = Math.max(32, (entry.width || 0) / 2);
        const textBox = { x: pageX - half, y: pageY, w: half * 2, h: 14 };
        assert.ok(!rectsOverlap(textBox, state.pitch), `${label}: "${entry.text}" overlaps the headline`);
        assert.ok(!rectsOverlap(textBox, state.brand), `${label}: "${entry.text}" overlaps the brand`);
        if (WORKER_NAMES.includes(entry.text)) {
          const nodeBox = { x: pageX - 6, y: pageY - 9 - 6, w: 12, h: 12 };
          assert.ok(!rectsOverlap(nodeBox, state.pitch), `${label}: "${entry.text}" node overlaps the headline`);
          assert.ok(!rectsOverlap(nodeBox, state.brand), `${label}: "${entry.text}" node overlaps the brand`);
        }
      }
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      assert.ok(overflow <= 1, `${label}: page overflows horizontally by ${overflow}px`);
    } finally {
      await page.close();
      await context.close();
    }
  }
}

async function clickUseAnother(page) {
  await page.evaluate(() => {
    const btns = [...document.querySelectorAll('.launcher-panel button')];
    const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Use another connection');
    if (!btn) throw new Error('Use another connection button not found');
    btn.click();
  });
}

async function clickChoiceBack(page) {
  await page.evaluate(() => {
    const form = [...document.querySelectorAll('.launcher-panel form')].find((f) =>
      f.textContent?.includes('Where do your projects live?') || f.querySelector('input[name="place"]'),
    );
    const scope = form ?? document.querySelector('.launcher-panel');
    const btn = [...scope.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === 'Back');
    if (!btn) throw new Error('choice Back button not found');
    btn.click();
  });
}

function isOpaque(color) {
  if (!color || color === 'transparent') return false;
  const m = color.match(/rgba?\(([^)]+)\)/);
  if (!m) return true;
  const parts = m[1].split(',').map((s) => s.trim());
  if (parts.length < 4) return true;
  return Number(parts[3]) === 1;
}

// Reads the computed background of a panel button found by exact text.
// `submit` selects the submit button (true) or a plain button (false).
async function buttonBg(page, text, submit) {
  return page.evaluate(
    ({ text, submit }) => {
      const btn = [...document.querySelectorAll('.launcher-panel button')].find(
        (b) =>
          (b.textContent ?? '').trim() === text &&
          (submit === undefined || (b.getAttribute('type') === 'submit') === submit),
      );
      if (!btn) throw new Error(`${text} button not found`);
      const cs = getComputedStyle(btn);
      return { color: cs.backgroundColor, image: cs.backgroundImage };
    },
    { text, submit },
  );
}

// Moves the mouse onto a panel button found by exact text, so :hover
// applies. A text selector would also match "Use another connection" for
// "Connect", so the button is located by exact text first.
async function hoverTextButton(page, text, submit) {
  const point = await page.evaluate(
    ({ text, submit }) => {
      const btn = [...document.querySelectorAll('.launcher-panel button')].find(
        (b) =>
          (b.textContent ?? '').trim() === text &&
          (submit === undefined || (b.getAttribute('type') === 'submit') === submit),
      );
      if (!btn) throw new Error(`${text} button not found`);
      btn.scrollIntoView({ block: 'center' });
      const r = btn.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    },
    { text, submit },
  );
  await page.mouse.move(point.x, point.y);
}

// Resolves the theme's ghost hover token the way the button sees it, so the
// comparison does not depend on how the token spells its colour.
async function ghostHoverColor(page) {
  return page.evaluate(() => {
    const probe = document.createElement('div');
    probe.style.cssText = 'position:absolute;left:-9999px;background:var(--button-ghost-hover);';
    document.body.appendChild(probe);
    const color = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return color;
  });
}

function assertGhostRest(label, name, state) {
  assert.equal(state.image, 'none', `${label}: ${name} rest has no background image (image=${state.image})`);
  assert.ok(
    state.color === 'rgba(0, 0, 0, 0)' || state.color === 'transparent',
    `${label}: ${name} rest is transparent (color=${state.color})`,
  );
}

function assertGhostHover(label, name, state, expected) {
  assert.equal(state.image, 'none', `${label}: ${name} hover has no background image (image=${state.image})`);
  assert.equal(state.color, expected, `${label}: ${name} hover shows the ghost hover token (color=${state.color} expected=${expected})`);
}

function assertSameOpaque(label, name, rest, hovered) {
  assert.ok(isOpaque(rest.color), `${label}: ${name} rest background is opaque (${rest.color})`);
  assert.equal(hovered.color, rest.color, `${label}: ${name} keeps its background on hover`);
}

// 14. Buttons keep their background under the mouse, dark and light: the
// primary Continue and both Connect buttons keep their opaque colour on
// hover, the default "Use another connection" shows its gradient token at
// rest and on hover, and the ghost Forget and Back buttons stay transparent
// at rest and show the theme's --button-ghost-hover colour on hover.
async function scenario14(browser, base) {
  for (const theme of [null, 'light']) {
    const label = theme ? 'light' : 'dark';
    const context = await browser.newContext({ viewport: { width: 1100, height: 720 } });
    const page = await context.newPage();
    try {
      const init = mockIpc(null, { mode: 'pending' })
        + (theme ? `\nwindow.__THEME__ = ${JSON.stringify(theme)};` : '');
      await page.addInitScript({ content: init });
      await page.goto(`${base}/index.html`);
      await waitForHeading(page, 'Where do your projects live?');
      if (theme) {
        await page.evaluate(() => document.documentElement.setAttribute('data-theme', window.__THEME__));
      }
      await page.waitForTimeout(400);
      const primarySel = '.launcher-panel button[type="submit"]';
      const rest = await page.evaluate((sel) => {
        const cs = getComputedStyle(document.querySelector(sel));
        return { color: cs.backgroundColor, image: cs.backgroundImage };
      }, primarySel);
      await page.hover(primarySel);
      await page.waitForTimeout(200);
      const hovered = await page.evaluate((sel) => {
        const cs = getComputedStyle(document.querySelector(sel));
        return { color: cs.backgroundColor, image: cs.backgroundImage };
      }, primarySel);
      assert.ok(isOpaque(rest.color), `${label}: primary rest background is opaque (${rest.color})`);
      assert.equal(hovered.color, rest.color, `${label}: primary keeps its background on hover`);
      await page.check('input[name="place"][value="ssh"]');
      await clickContinue(page);
      await waitForHeading(page, 'Connect to your server');
      await page.mouse.move(5, 5);
      await page.waitForTimeout(300);
      const sshConnectRest = await buttonBg(page, 'Connect', true);
      await hoverTextButton(page, 'Connect', true);
      await page.waitForTimeout(400);
      const sshConnectHovered = await buttonBg(page, 'Connect', true);
      assertSameOpaque(label, 'SSH Connect', sshConnectRest, sshConnectHovered);
      await page.mouse.move(5, 5);
      await page.waitForTimeout(300);
      const sshBackRest = await buttonBg(page, 'Back', false);
      const sshGhost = await ghostHoverColor(page);
      await hoverTextButton(page, 'Back', false);
      await page.waitForTimeout(400);
      const sshBackHovered = await buttonBg(page, 'Back', false);
      assertGhostRest(label, 'SSH Back', sshBackRest);
      assertGhostHover(label, 'SSH Back', sshBackHovered, sshGhost);
    } finally {
      await page.close();
      await context.close();
    }
    const context2 = await browser.newContext({ viewport: { width: 1100, height: 720 } });
    const again = await context2.newPage();
    try {
      const init = mockIpc(DIRECT_SAVED, { mode: 'pending' })
        + (theme ? `\nwindow.__THEME__ = ${JSON.stringify(theme)};` : '');
      await again.addInitScript({ content: init });
      await again.goto(`${base}/index.html`);
      await waitForHeading(again, 'Welcome back');
      if (theme) {
        await again.evaluate(() => document.documentElement.setAttribute('data-theme', window.__THEME__));
      }
      await again.waitForTimeout(400);
      await again.mouse.move(5, 5);
      await again.waitForTimeout(300);
      const savedConnectRest = await buttonBg(again, 'Connect', false);
      await hoverTextButton(again, 'Connect', false);
      await again.waitForTimeout(400);
      const savedConnectHovered = await buttonBg(again, 'Connect', false);
      assertSameOpaque(label, 'saved Connect', savedConnectRest, savedConnectHovered);
      await again.mouse.move(5, 5);
      await again.waitForTimeout(300);
      const forgetRest = await buttonBg(again, 'Forget', false);
      const cardGhost = await ghostHoverColor(again);
      await hoverTextButton(again, 'Forget', false);
      await again.waitForTimeout(400);
      const forgetHovered = await buttonBg(again, 'Forget', false);
      assertGhostRest(label, 'Forget', forgetRest);
      assertGhostHover(label, 'Forget', forgetHovered, cardGhost);
      const sel = 'button:has-text("Use another connection")';
      const rest = await again.evaluate(() => {
        const btn = [...document.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === 'Use another connection');
        const cs = getComputedStyle(btn);
        return { color: cs.backgroundColor, image: cs.backgroundImage };
      });
      await again.hover(sel);
      await again.waitForTimeout(200);
      const hovered = await again.evaluate(() => {
        const btn = [...document.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === 'Use another connection');
        const cs = getComputedStyle(btn);
        return { color: cs.backgroundColor, image: cs.backgroundImage };
      });
      for (const [name, state] of [['rest', rest], ['hover', hovered]]) {
        assert.ok(
          state.image.includes('gradient') || isOpaque(state.color),
          `${label}: default ${name} shows its gradient token or an opaque colour (image=${state.image} color=${state.color})`,
        );
      }
      await clickUseAnother(again);
      await waitForHeading(again, 'Where do your projects live?');
      await again.mouse.move(5, 5);
      await again.waitForTimeout(300);
      const choiceBackRest = await buttonBg(again, 'Back', false);
      const choiceGhost = await ghostHoverColor(again);
      await hoverTextButton(again, 'Back', false);
      await again.waitForTimeout(400);
      const choiceBackHovered = await buttonBg(again, 'Back', false);
      assertGhostRest(label, 'choice Back', choiceBackRest);
      assertGhostHover(label, 'choice Back', choiceBackHovered, choiceGhost);
    } finally {
      await again.close();
      await context2.close();
    }
  }
}

const OVERFLOW_SAVED = { server: 'http://100.64.100.100:7317/', tunnel: null };
const LONG_HOST_SAVED = {
  server: '',
  tunnel: {
    host: 'h'.repeat(60),
    user: 'agent',
    key_path: null,
    remote_port: 7317,
    ssh_port: 22,
  },
};

// 15. Saved card keeps both buttons inside at 400, 860, 1100 and 1440 px,
// for a long direct address and for a 60-character SSH host.
async function scenario15(browser, base) {
  assert.equal(LONG_HOST_SAVED.tunnel.host.length, 60, 'SSH host is 60 characters');
  for (const saved of [OVERFLOW_SAVED, LONG_HOST_SAVED]) {
    for (const width of [400, 860, 1100, 1440]) {
      const label = `${width}px (${saved.tunnel ? 'long SSH host' : 'long address'})`;
      const context = await browser.newContext({ viewport: { width, height: 720 } });
      const page = await context.newPage();
      try {
        await page.addInitScript({ content: mockIpc(saved, { mode: 'pending' }) });
        await page.goto(`${base}/index.html`);
        await waitForHeading(page, 'Welcome back');
        await page.waitForTimeout(400);
        const rects = await page.evaluate(() => {
          const btns = [...document.querySelectorAll('button')];
          const connect = btns.find((b) => (b.textContent ?? '').trim() === 'Connect' && b.getAttribute('type') !== 'submit');
          const forget = btns.find((b) => (b.textContent ?? '').trim() === 'Forget');
          const card = connect.parentElement.parentElement;
          const rect = (el) => {
            const r = el.getBoundingClientRect();
            return { left: r.left, right: r.right, top: r.top, bottom: r.bottom };
          };
          return { card: rect(card), connect: rect(connect), forget: rect(forget) };
        });
        for (const name of ['connect', 'forget']) {
          const r = rects[name];
          assert.ok(r.left >= rects.card.left - 1, `${label}: ${name} starts inside the card`);
          assert.ok(r.right <= rects.card.right + 1, `${label}: ${name} ends inside the card`);
        }
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        assert.ok(overflow <= 1, `${label}: page overflows horizontally by ${overflow}px`);
      } finally {
        await page.close();
        await context.close();
      }
    }
  }
}

// 16. After a failed saved connection, "Use another connection" clears the
// error, the attempt and the typed token: the SSH form opens clean.
async function scenario16(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'reject', delay: 200, message: 'The token was rejected' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    await clickSavedConnect(page);
    await page.waitForFunction(
      () => !!document.getElementById('saved-token'),
      undefined,
      { timeout: 10000 },
    );
    await page.fill('#saved-token', 'typed-token');
    await clickUseAnother(page);
    await waitForHeading(page, 'Where do your projects live?');
    const panel = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.ok(!panel.includes('The token was rejected'), 'the old error is cleared from the choice');
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    const state = await page.evaluate(() => ({
      token: document.getElementById('token')?.value,
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
    }));
    assert.equal(state.token, '', 'the typed token is not carried into the SSH form');
    assert.ok(!state.panel.includes('The token was rejected'), 'the old error is not shown on the SSH form');
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'only the failed saved connection called connect');
  } finally {
    await page.close();
  }
}

// 17. Errors with no retry step are still shown exactly once: a failed
// Forget keeps the card and shows its message, and a failed lookup shows
// its message on the choice step.
async function scenario17(browser, base) {
  const forgetPage = await browser.newPage();
  try {
    await forgetPage.addInitScript({
      content: `
window.__CALLS__ = [];
window.__TAURI__ = { core: { invoke: async (cmd, args) => {
  window.__CALLS__.push({ cmd, args });
  if (cmd === 'saved_server') return ${JSON.stringify(DIRECT_SAVED)};
  if (cmd === 'connect') { await new Promise(() => {}); }
  if (cmd === 'forget_saved') { throw new Error('cannot forget'); }
  throw new Error('unexpected command ' + cmd);
} } };`,
    });
    await forgetPage.goto(`${base}/index.html`);
    await waitForHeading(forgetPage, 'Welcome back');
    await forgetPage.evaluate(() => {
      const btn = [...document.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === 'Forget');
      if (!btn) throw new Error('Forget button not found');
      btn.click();
    });
    await forgetPage.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('cannot forget'),
      undefined,
      { timeout: 10000 },
    );
    const state = await forgetPage.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      heading: document.querySelector('.launcher-panel h1')?.textContent,
      connect: [...document.querySelectorAll('button')].some((b) => (b.textContent ?? '').trim() === 'Connect'),
    }));
    assert.equal(state.heading, 'Welcome back', 'a failed Forget keeps the saved card');
    assert.ok(state.connect, 'the card Connect button is still there after a failed Forget');
    assert.equal(state.panel.split('cannot forget').length - 1, 1, 'the Forget error is shown exactly once, word for word');
    assert.equal((await connectCalls(forgetPage)).length, 0, 'a failed Forget makes no connect call');
  } finally {
    await forgetPage.close();
  }
  const lookupPage = await browser.newPage();
  try {
    await lookupPage.addInitScript({
      content: `
window.__CALLS__ = [];
window.__TAURI__ = { core: { invoke: async (cmd, args) => {
  window.__CALLS__.push({ cmd, args });
  if (cmd === 'saved_server') { throw new Error('keychain locked'); }
  if (cmd === 'connect') { await new Promise(() => {}); }
  if (cmd === 'forget_saved') return undefined;
  throw new Error('unexpected command ' + cmd);
} } };`,
    });
    await lookupPage.goto(`${base}/index.html`);
    await waitForHeading(lookupPage, 'Where do your projects live?');
    await lookupPage.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('keychain locked'),
      undefined,
      { timeout: 10000 },
    );
    const panel = await lookupPage.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.equal(panel.split('keychain locked').length - 1, 1, 'the lookup error is shown exactly once, word for word');
    assert.equal((await connectCalls(lookupPage)).length, 0, 'a failed lookup makes no connect call');
  } finally {
    await lookupPage.close();
  }
}

// 18. Saved subtitles: a non-loopback https record is a direct connection,
// and [::1] is this computer.
async function scenario18(browser, base) {
  const httpsPage = await browser.newPage();
  try {
    await httpsPage.addInitScript({
      content: mockIpc({ server: 'https://mlk-server:7317', tunnel: null }, { mode: 'pending' }),
    });
    await httpsPage.goto(`${base}/index.html`);
    await waitForHeading(httpsPage, 'Welcome back');
    const card = await httpsPage.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /direct connection/, 'a saved https address is a direct connection');
    assert.ok(!card.includes('not encrypted'), 'a saved https address does not warn about encryption');
  } finally {
    await httpsPage.close();
  }
  const loopPage = await browser.newPage();
  try {
    await loopPage.addInitScript({
      content: mockIpc({ server: 'http://[::1]:7317', tunnel: null }, { mode: 'pending' }),
    });
    await loopPage.goto(`${base}/index.html`);
    await waitForHeading(loopPage, 'Welcome back');
    const card = await loopPage.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(card, /this computer/, '[::1] is this computer');
  } finally {
    await loopPage.close();
  }
}

// 19. The choice opened with "Use another connection" has a ghost Back
// button that returns to the card without connecting; without a saved
// connection there is no such button.
async function scenario19(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(SSH_SAVED, { mode: 'reject', delay: 200, message: 'The token was rejected' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    await clickUseAnother(page);
    await waitForHeading(page, 'Where do your projects live?');
    const back = await page.evaluate(() => {
      const btns = [...document.querySelectorAll('.launcher-panel button')];
      const btn = btns.find((b) => (b.textContent ?? '').trim() === 'Back');
      return btn ? { found: true, type: btn.getAttribute('type') } : { found: false, type: null };
    });
    assert.ok(back.found, 'the choice opened from the card has a Back button');
    assert.equal(back.type, 'button', 'Back does not submit the form');
    // Carry a typed token onto the choice via the SSH form's Back (which
    // keeps typed values), then take the choice Back to the card.
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    await page.fill('#token', 'typed-token');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    await clickChoiceBack(page);
    await waitForHeading(page, 'Welcome back');
    const state = await page.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      connect: [...document.querySelectorAll('button')].some((b) => (b.textContent ?? '').trim() === 'Connect'),
    }));
    assert.ok(state.connect, 'Back returns to the saved card');
    assert.equal((await connectCalls(page)).length, 0, 'the round trip to the card makes no connect call');
    // The card retry field proves the token was cleared along the way.
    await clickSavedConnect(page);
    await page.waitForFunction(
      () => !!document.getElementById('saved-token'),
      undefined,
      { timeout: 10000 },
    );
    const retryToken = await page.evaluate(() => document.getElementById('saved-token')?.value);
    assert.equal(retryToken, '', 'Back clears the typed token');
    const retryPanel = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.equal(retryPanel.split('The token was rejected').length - 1, 1, 'the card error is shown exactly once');
  } finally {
    await page.close();
  }
  const fresh = await browser.newPage();
  try {
    await fresh.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await fresh.goto(`${base}/index.html`);
    await waitForHeading(fresh, 'Where do your projects live?');
    const back = await fresh.evaluate(() =>
      [...document.querySelectorAll('.launcher-panel button')].some((b) => (b.textContent ?? '').trim() === 'Back'),
    );
    assert.ok(!back, 'without a saved connection the choice has no Back button');
  } finally {
    await fresh.close();
  }
}

// 20. Private network: choosing it opens the form with zero connect calls;
// Connect stays disabled until an address is typed and the box is ticked;
// changing the address unticks the box; Back keeps typed values.
async function scenario20(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="private"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect over your private network');
    assert.equal((await connectCalls(page)).length, 0, 'Continue to the private form makes no connect call');
    const intro = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(intro, /Your private network must be connected on both machines/, 'the form names the VPN requirement');
    assert.match(intro, /On ordinary Wi-Fi or the internet, use SSH instead/, 'the form points plain Wi-Fi at SSH');
    const initial = await page.evaluate(() => ({
      heading: document.querySelector('.launcher-panel h1')?.textContent,
      placeholder: document.getElementById('private-address')?.placeholder,
      box: document.getElementById('private-ok')?.getAttribute('aria-checked'),
      disabled: document.querySelector('.launcher-panel button[type="submit"]')?.disabled,
    }));
    assert.equal(initial.placeholder, '100.64.0.10:7317', 'the address field shows a private example');
    assert.equal(initial.box, 'false', 'the encryption box starts unticked');
    assert.equal(initial.disabled, true, 'Connect starts disabled');
    await page.click('#private-ok');
    const tickedEmpty = await page.evaluate(() => ({
      box: document.getElementById('private-ok')?.getAttribute('aria-checked'),
      disabled: document.querySelector('.launcher-panel button[type="submit"]')?.disabled,
    }));
    assert.equal(tickedEmpty.box, 'true', 'the box ticks');
    assert.equal(tickedEmpty.disabled, true, 'Connect stays disabled with no address');
    await page.fill('#private-address', '100.64.0.10:7317');
    const afterEdit = await page.evaluate(() => ({
      box: document.getElementById('private-ok')?.getAttribute('aria-checked'),
      disabled: document.querySelector('.launcher-panel button[type="submit"]')?.disabled,
    }));
    assert.equal(afterEdit.box, 'false', 'changing the address unticks the box');
    assert.equal(afterEdit.disabled, true, 'Connect stays disabled until the box is ticked again');
    await page.fill('#token', 'typed-token');
    await page.click('#private-ok');
    await waitForSubmitEnabled(page);
    const ready = await page.evaluate(() => ({
      box: document.getElementById('private-ok')?.getAttribute('aria-checked'),
      disabled: document.querySelector('.launcher-panel button[type="submit"]')?.disabled,
    }));
    assert.equal(ready.box, 'true', 'the box ticks again');
    assert.equal(ready.disabled, false, 'Connect enables with an address and a ticked box');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    assert.equal((await connectCalls(page)).length, 0, 'the round trip to the choice makes no connect call');
    const checked = await page.evaluate(
      () => document.querySelector('input[name="place"]:checked')?.value,
    );
    assert.equal(checked, 'private', 'the private choice is kept');
    await clickContinue(page);
    await waitForHeading(page, 'Connect over your private network');
    const kept = await page.evaluate(() => ({
      address: document.getElementById('private-address')?.value,
      token: document.getElementById('token')?.value,
    }));
    assert.deepEqual(kept, { address: '100.64.0.10:7317', token: 'typed-token' }, 'typed values are kept');
    assert.equal((await connectCalls(page)).length, 0, 'still no connect call');
  } finally {
    await page.close();
  }
}

// 21. Private network connect: an invalid address shows its hint and makes
// no call; a bare address connects as http with port 7317; a refused
// connection keeps the raw error, adds the VPN hint, and focuses Try again.
async function scenario21(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'no route to host' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="private"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect over your private network');
    await page.fill('#private-address', 'not a host');
    await page.click('#private-ok');
    await clickContinue(page);
    await page.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('Enter an address like 100.64.0.10:7317'),
      undefined,
      { timeout: 10000 },
    );
    assert.equal((await connectCalls(page)).length, 0, 'an invalid address makes no connect call');
    const focused = await page.evaluate(() => document.activeElement?.id);
    assert.equal(focused, 'private-address', 'an invalid address focuses the address field');
    await page.fill('#private-address', '100.64.0.10');
    await page.fill('#token', 'typed-token');
    await page.click('#private-ok');
    await waitForSubmitEnabled(page);
    await clickContinue(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after Connect');
    assert.deepEqual(ipc[0], {
      server: 'http://100.64.0.10:7317',
      token: 'typed-token',
      remember: true,
      tunnel: null,
    });
    await page.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('no route to host'),
      undefined,
      { timeout: 10000 },
    );
    const panel = await page.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.match(panel, /no route to host/, 'the raw error text stays visible');
    assert.match(panel, /Check that Tailscale or your VPN is connected on this computer/, 'any other error adds the VPN hint');
    const focus = await page.evaluate(() => ({
      active: document.activeElement?.textContent?.trim(),
      submit: document.activeElement?.getAttribute('type'),
    }));
    assert.equal(focus.active, 'Try again', 'a refused connection focuses Try again, not the token field');
    assert.equal(focus.submit, 'submit', 'the focused Try again submits the form');
    const submit = await page.evaluate(() => document.querySelector('.launcher-panel button[type="submit"]')?.textContent?.trim());
    assert.equal(submit, 'Try again', 'the private button becomes Try again after a failure');
  } finally {
    await page.close();
  }
  const rejected = await browser.newPage();
  try {
    await rejected.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'The token was rejected' }) });
    await rejected.goto(`${base}/index.html`);
    await waitForHeading(rejected, 'Where do your projects live?');
    await rejected.check('input[name="place"][value="private"]');
    await clickContinue(rejected);
    await waitForHeading(rejected, 'Connect over your private network');
    await rejected.fill('#private-address', '100.64.0.10:7317');
    await rejected.click('#private-ok');
    await waitForSubmitEnabled(rejected);
    await clickContinue(rejected);
    await rejected.waitForFunction(
      () => document.activeElement?.id === 'token' && (document.querySelector('.launcher-panel')?.textContent ?? '').includes('The token was rejected'),
      undefined,
      { timeout: 10000 },
    );
    const panel = await rejected.evaluate(() => document.querySelector('.launcher-panel')?.textContent ?? '');
    assert.ok(!panel.includes('Check that Tailscale'), 'a rejected token adds no VPN hint');
  } finally {
    await rejected.close();
  }
}

// 22. This computer, anything else: no token field is offered, the raw
// error stays visible, Try again sends an empty token, and "Choose another
// place" returns to the choice without connecting.
async function scenario22(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'connection refused' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await clickContinue(page);
    await waitForHeading(page, "agent2mind isn't running on this computer");
    const state = await page.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      token: !!document.getElementById('token'),
      buttons: [...document.querySelectorAll('.launcher-panel button')].map((b) => (b.textContent ?? '').trim()),
    }));
    assert.match(state.panel, /If it runs on a server, choose another place/, 'the line names the way out the page offers');
    assert.ok(
      !state.panel.includes('Start it here'),
      'the line offers no start that the page cannot do',
    );
    assert.match(state.panel, /connection refused/, 'the raw error text stays visible');
    assert.equal(state.token, false, 'no token field is offered when the token was not rejected');
    assert.ok(state.buttons.includes('Try again'), 'Try again is offered');
    assert.ok(state.buttons.includes('Choose another place'), 'Choose another place is offered');
    const ipc1 = await connectCalls(page);
    assert.equal(ipc1.length, 1, 'Continue sends exactly one connect call');
    const focus = await page.evaluate(() => document.activeElement?.textContent?.trim());
    assert.equal(focus, 'Try again', 'the failure focuses Try again, not a token field');
    await page.evaluate(() => {
      const btn = [...document.querySelectorAll('.launcher-panel button[type="submit"]')].find(
        (b) => (b.textContent ?? '').trim() === 'Try again',
      );
      if (!btn) throw new Error('Try again button not found');
      btn.click();
    });
    await waitForConnectCount(page, 2);
    const ipc2 = await connectCalls(page);
    assert.deepEqual(ipc2[1], {
      server: 'http://127.0.0.1:7317',
      token: '',
      remember: true,
      tunnel: null,
    });
    // The retry connects first (the form unmounts while busy), so wait for
    // the failure to land and the choice button to come back before clicking.
    await waitForHeading(page, "agent2mind isn't running on this computer");
    await waitForSubmitEnabled(page);
    await page.evaluate(() => {
      const btn = [...document.querySelectorAll('.launcher-panel button')].find(
        (b) => (b.textContent ?? '').trim() === 'Choose another place',
      );
      if (!btn) throw new Error('Choose another place button not found');
      btn.click();
    });
    await waitForHeading(page, 'Where do your projects live?');
    assert.equal((await connectCalls(page)).length, 2, 'going back makes no further connect call');
  } finally {
    await page.close();
  }
}

// 23. SSH form validation: an empty Server or Username names its field,
// focuses it, and makes no call; a filled form connects once.
async function scenario23(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'reject', delay: 200, message: 'no route to host' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="ssh"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect to your server');
    await clickContinue(page);
    await page.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('Enter the server name'),
      undefined,
      { timeout: 10000 },
    );
    const both = await page.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      focused: document.activeElement?.id,
    }));
    assert.match(both.panel, /Enter the server name/, 'an empty Server names its field');
    assert.match(both.panel, /Enter your username/, 'an empty Username names its field');
    assert.equal(both.focused, 'host', 'an empty Server focuses the Server field');
    assert.equal((await connectCalls(page)).length, 0, 'empty fields make no connect call');
    await page.fill('#user', 'agent');
    await clickContinue(page);
    await page.waitForTimeout(400);
    const serverOnly = await page.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      focused: document.activeElement?.id,
    }));
    assert.match(serverOnly.panel, /Enter the server name/, 'a missing Server still blocks with its message');
    assert.ok(!serverOnly.panel.includes('Enter your username'), 'a filled Username clears its message');
    assert.equal(serverOnly.focused, 'host', 'a missing Server focuses the Server field');
    assert.equal((await connectCalls(page)).length, 0, 'still no connect call');
    await page.fill('#host', 'mlk-server');
    await page.fill('#token', 'typed-token');
    await clickContinue(page);
    await waitForConnectCount(page, 1);
    const ipc = await connectCalls(page);
    assert.equal(ipc.length, 1, 'exactly one connect call after filling the fields');
    assert.deepEqual(ipc[0], {
      server: '',
      token: 'typed-token',
      remember: true,
      tunnel: {
        host: 'mlk-server',
        user: 'agent',
        key_path: null,
        remote_port: 7317,
        ssh_port: 22,
      },
    });
  } finally {
    await page.close();
  }
}

// 24. Saved retry token rule: a refused connection that is not a rejected
// token shows no token field, and Try again retries with an empty token.
async function scenario24(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(DIRECT_SAVED, { mode: 'reject', delay: 200, message: 'connection refused' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Welcome back');
    await clickSavedConnect(page);
    await page.waitForFunction(
      () => (document.querySelector('.launcher-panel')?.textContent ?? '').includes('connection refused'),
      undefined,
      { timeout: 10000 },
    );
    const state = await page.evaluate(() => ({
      panel: document.querySelector('.launcher-panel')?.textContent ?? '',
      token: !!document.getElementById('saved-token'),
      focus: document.activeElement?.textContent?.trim(),
    }));
    assert.match(state.panel, /connection refused/, 'the raw error stays visible on the card');
    assert.equal(state.token, false, 'no token field is offered when the token was not rejected');
    assert.equal(state.focus, 'Try again', 'the failure focuses Try again');
    const ipc1 = await connectCalls(page);
    assert.equal(ipc1.length, 1, 'card Connect sends exactly one connect call');
    await page.evaluate(() => {
      const btn = [...document.querySelectorAll('.launcher-panel button[type="submit"]')].find(
        (b) => (b.textContent ?? '').trim() === 'Try again',
      );
      if (!btn) throw new Error('Try again button not found');
      btn.click();
    });
    await waitForConnectCount(page, 2);
    const ipc2 = await connectCalls(page);
    assert.deepEqual(ipc2[1], {
      server: DIRECT_SAVED.server,
      token: '',
      remember: true,
      tunnel: null,
    });
  } finally {
    await page.close();
  }
}

// 25. Private form layout: at every supported size, dark and light, the
// page never scrolls sideways and its Connect stays reachable once the
// address is typed and the box is ticked.
async function scenarioPrivateLayout(browser, base) {
  for (const size of LAYOUT_CASES) {
    for (const theme of [null, 'light']) {
      const label = `${size.width}x${size.height}${theme ? ` (${theme})` : ''}`;
      const context = await browser.newContext({
        viewport: { width: size.width, height: size.height },
        reducedMotion: 'reduce',
      });
      const page = await context.newPage();
      try {
        const init = mockIpc(null, { mode: 'pending' })
          + (theme ? `\nwindow.__THEME__ = ${JSON.stringify(theme)};` : '');
        await page.addInitScript({ content: init });
        await page.goto(`${base}/index.html`);
        await waitForHeading(page, 'Where do your projects live?');
        if (theme) {
          await page.evaluate(() => document.documentElement.setAttribute('data-theme', window.__THEME__));
        }
        await page.check('input[name="place"][value="private"]');
        await clickContinue(page);
        await waitForHeading(page, 'Connect over your private network');
        await page.waitForTimeout(400);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        assert.ok(overflow <= 1, `${label}: private form overflows horizontally by ${overflow}px`);
        await page.fill('#private-address', '100.64.0.10:7317');
        await page.click('#private-ok');
        await waitForSubmitEnabled(page);
        const reachable = await page.evaluate(() => {
          const btn = document.querySelector('.launcher-panel button[type="submit"]');
          if (!btn || btn.disabled) return { ok: false, why: 'Connect missing or disabled' };
          btn.scrollIntoView({ block: 'nearest' });
          const r = btn.getBoundingClientRect();
          const vw = document.documentElement.clientWidth;
          const vh = document.documentElement.clientHeight;
          const inView = r.width > 0 && r.left >= 0 && r.right <= vw + 1 && r.top >= 0 && r.bottom <= vh + 1;
          return { ok: inView, why: inView ? '' : `rect ${JSON.stringify(r)} vs ${vw}x${vh}` };
        });
        assert.ok(reachable.ok, `${label}: private Connect is reachable (${reachable.why})`);
      } finally {
        await page.close();
        await context.close();
      }
    }
  }
}

// 26. An explicit HTTP default port must never become the app's default.
async function scenario26(browser, base, input, expected) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="private"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect over your private network');
    await page.fill('#private-address', input);
    await page.fill('#token', 'typed-token');
    await page.click('#private-ok');
    await waitForSubmitEnabled(page);
    await clickContinue(page);
    await waitForConnectCount(page, 1);
    assert.deepEqual(await connectCalls(page), [{
      server: expected,
      token: 'typed-token',
      remember: true,
      tunnel: null,
    }], 'Connect sends exactly the typed server on port 80');
  } finally {
    await page.close();
  }
}

// 27. A malformed scheme must show the address hint without sending a token.
async function scenario27(browser, base) {
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="private"]');
    await clickContinue(page);
    await waitForHeading(page, 'Connect over your private network');
    await page.fill('#private-address', 'https:/100.64.0.10');
    await page.fill('#token', 'typed-token');
    await page.click('#private-ok');
    await waitForSubmitEnabled(page);
    await clickContinue(page);
    await page.waitForFunction(() =>
      (document.querySelector('.launcher-panel')?.textContent ?? '').includes('Enter an address like 100.64.0.10:7317')
      || (window.__CALLS__ || []).some((call) => call.cmd === 'connect'),
    );
    assert.equal((await connectCalls(page)).length, 0, 'a malformed scheme makes zero connect calls');
    assert.equal(await page.locator('.launcher-error').textContent(), 'Enter an address like 100.64.0.10:7317');
    assert.equal(await page.evaluate(() => document.activeElement?.id), 'private-address');
  } finally {
    await page.close();
  }
}

// 28. Back keeps a token only when Continue opens the same place. Changing
// the selected radio and changing it back must also keep the original token.
async function scenario28(browser, base, from, to) {
  const headings = { ssh: 'Connect to your server', private: 'Connect over your private network' };
  const page = await browser.newPage();
  try {
    await page.addInitScript({ content: mockIpc(null, { mode: 'pending' }) });
    await page.goto(`${base}/index.html`);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check(`input[name="place"][value="${from}"]`);
    await clickContinue(page);
    await waitForHeading(page, headings[from]);
    await page.fill('#token', 'typed-token');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check(`input[name="place"][value="${to}"]`);
    await page.check(`input[name="place"][value="${from}"]`);
    await clickContinue(page);
    await waitForHeading(page, headings[from]);
    assert.equal(await page.inputValue('#token'), 'typed-token', 'Continue to the same place keeps the token');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check(`input[name="place"][value="${to}"]`);
    await clickContinue(page);
    await waitForHeading(page, headings[to]);
    assert.equal(await page.inputValue('#token'), '', 'Continue to a different place clears the token');
    assert.equal((await connectCalls(page)).length, 0, 'changing places never connects');
    await page.fill('#token', 'other-place-token');
    await clickBack(page);
    await waitForHeading(page, 'Where do your projects live?');
    await page.check('input[name="place"][value="local"]');
    await clickContinue(page);
    await waitForConnectCount(page, 1);
    assert.deepEqual(await connectCalls(page), [{
      server: 'http://127.0.0.1:7317', token: '', remember: true, tunnel: null,
    }], 'This computer Continue always sends an empty token');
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
const cspMessages = [];
browser.on('context', (context) => {
  context.on('page', (page) => {
    page.on('console', (message) => {
      if (message.text().includes('Content Security Policy')) cspMessages.push(message.text());
    });
  });
});
let failed = 0;
try {
  const scenarios = [
    ['scenario 1 (choice asks where projects live, double Continue sends the loopback request once)', scenario1],
    ['scenario 2 (refused This computer focuses the token field, Try again sends it)', scenario2],
    ['scenario 3 (SSH form opens without connecting, Connect sends the tunnel request)', scenario3],
    ['scenario 4 (Back returns to the choice and keeps typed values)', scenario4],
    ['scenario 5 (keyboard moves between the radio options)', scenario5],
    ['scenario 6 (saved SSH waits, clicking Connect sends the tunnel record once)', scenario6],
    ['scenario 7 (saved plain address warns but still connects once)', scenario7],
    ['scenario 8 (saved This computer connects with the loopback request)', scenario8],
    ['scenario 9 (saved view focuses Connect, Enter connects once)', scenario9],
    ['scenario 10 (failed saved connection retries with the typed token)', scenario10],
    ['scenario 11 (slow saved lookup keeps the typed SSH form; Use another connection opens the choice)', scenario11],
    ['scenario 12 (no sideways scrolling, Continue reachable, dark and light)', scenarioLayout],
    ['scenario 13 (fleet nodes and labels clear the brand and headline)', scenarioGeometry],
    ['scenario 14 (buttons keep their background at rest and on hover, dark and light)', scenario14],
    ['scenario 15 (saved card keeps both buttons inside at 400-1440px)', scenario15],
    ['scenario 16 (Use another connection clears the error, attempt and token)', scenario16],
    ['scenario 17 (failed Forget and failed lookup show their error exactly once)', scenario17],
    ['scenario 18 (https is a direct connection, [::1] is this computer)', scenario18],
    ['scenario 19 (choice Back returns to the card without connecting)', scenario19],
    ['scenario 20 (private choice opens its form gated and keeps typed values)', scenario20],
    ['scenario 21 (private address validation, connect request, VPN hint and focus)', scenario21],
    ['scenario 22 (refused This computer offers no token field and retries empty)', scenario22],
    ['scenario 23 (SSH empty fields name their field, focus it and make no call)', scenario23],
    ['scenario 24 (saved retry without a rejected token sends an empty token)', scenario24],
    ['scenario 25 (private form never scrolls sideways, Connect stays reachable)', scenarioPrivateLayout],
    ...[
      ['100.64.0.10:80', 'http://100.64.0.10'],
      ['http://100.64.0.10:80', 'http://100.64.0.10'],
      ['[fd7a::1]:80', 'http://[fd7a::1]'],
    ].map(([input, expected]) => [
      `scenario 26 (explicit port 80: ${input})`,
      (browser, base) => scenario26(browser, base, input, expected),
    ]),
    ['scenario 27 (malformed scheme shows the hint with zero connect calls)', scenario27],
    ['scenario 28 (SSH to private clears the token; same place keeps it)',
      (browser, base) => scenario28(browser, base, 'ssh', 'private')],
    ['scenario 28 (private to SSH clears the token; same place keeps it)',
      (browser, base) => scenario28(browser, base, 'private', 'ssh')],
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
  for (const message of cspMessages) {
    failed += 1;
    console.log(`FAIL Content Security Policy: ${message}`);
  }
} finally {
  await browser.close();
  server.close();
}
process.exit(failed === 0 ? 0 : 1);
