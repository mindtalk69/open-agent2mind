// Tests for tools/check-tokens.mjs. No network: upstream fetches are injected.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkLocal, checkUpstream, sha256Hex, update, upstreamUrl } from './check-tokens.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const UI_DIR = join(ROOT, 'tauri/ui');
const SCRIPT = join(ROOT, 'tools/check-tokens.mjs');

function scratchCopy() {
  const root = mkdtempSync(join(tmpdir(), 'check-tokens-'));
  const dir = join(root, 'tauri/ui');
  mkdirSync(dir, { recursive: true });
  mkdirSync(join(root, 'tools'));
  cpSync(SCRIPT, join(root, 'tools/check-tokens.mjs'));
  cpSync(join(UI_DIR, 'tokens.css'), join(dir, 'tokens.css'));
  cpSync(join(UI_DIR, 'tokens.lock.json'), join(dir, 'tokens.lock.json'));
  return dir;
}

function flipOneByte(dir) {
  const path = join(dir, 'tokens.css');
  const bytes = readFileSync(path);
  const index = bytes.indexOf(0x7b); // '{': present in every rule, value irrelevant
  assert.notEqual(index, -1, 'tokens.css should contain a { byte to flip');
  bytes[index] = 0x5b; // '['
  writeFileSync(path, bytes);
}

const localText = () => readFileSync(join(UI_DIR, 'tokens.css'), 'utf8');

test('sha256Hex returns lowercase hex of the input bytes', () => {
  assert.equal(
    sha256Hex(Buffer.from('abc', 'utf8')),
    'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
  );
});

test('the real committed pair passes checkLocal', () => {
  const result = checkLocal({ dir: UI_DIR });
  assert.equal(result.ok, true);
  assert.equal(result.actual, result.expected);
});

test('one flipped byte fails checkLocal, and the CLI exits 1 on that copy', () => {
  const dir = scratchCopy();
  flipOneByte(dir);
  assert.equal(checkLocal({ dir }).ok, false);

  const run = spawnSync(process.execPath, [join(dir, '../../tools/check-tokens.mjs')], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /local check failed/);
  assert.match(run.stderr, /resync: node tools\/check-tokens\.mjs --update /);
});

test('an intact scratch copy passes the CLI with exit 0', () => {
  const dir = scratchCopy();
  const run = spawnSync(process.execPath, [join(dir, '../../tools/check-tokens.mjs')], { encoding: 'utf8' });
  assert.equal(run.status, 0);
  assert.match(run.stdout, /tokens ok/);
});

test('the CLI rejects --dir as an unknown argument without touching its target', () => {
  const target = '/tmp/x';
  const before = existsSync(target) ? lstatSync(target) : null;
  const run = spawnSync(process.execPath, [SCRIPT, '--dir', target], { encoding: 'utf8' });
  assert.equal(run.status, 2);
  assert.match(run.stderr, /unknown argument "--dir"/);
  assert.doesNotMatch(run.stderr, /\[--dir/);
  assert.deepEqual(existsSync(target) ? lstatSync(target) : null, before);
});

test('checkLocal rejects empty tokens.css even when its lock matches', () => {
  const dir = scratchCopy();
  writeFileSync(join(dir, 'tokens.css'), '');
  const lock = JSON.parse(readFileSync(join(dir, 'tokens.lock.json'), 'utf8'));
  lock.sha256 = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
  writeFileSync(join(dir, 'tokens.lock.json'), JSON.stringify(lock));
  assert.deepEqual(checkLocal({ dir }), { ok: false, expected: lock.sha256, actual: lock.sha256 });
  const run = spawnSync(process.execPath, [join(dir, '../../tools/check-tokens.mjs')], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /local check failed/);
});

test('upstreamUrl accepts main and a 40-hex sha under the fixed repository', () => {
  for (const ref of ['main', 'a'.repeat(40)]) {
    assert.equal(upstreamUrl(ref), `https://raw.githubusercontent.com/mindtalk69/agent2mind/${ref}/public/tokens.css`);
  }
});

test('upstreamUrl rejects unsafe or invalid refs and names the rejected ref', () => {
  for (const ref of ['../../../../attacker/x', 'main/../x', '', 'MAIN', 'a'.repeat(39)]) {
    assert.throws(() => upstreamUrl(ref), (err) => {
      assert.ok(err instanceof Error);
      assert.ok(err.message.includes(JSON.stringify(ref)), `error should name ${JSON.stringify(ref)}`);
      return true;
    });
  }
});

test('checkUpstream rejects an invalid ref without fetching', async () => {
  let calls = 0;
  await assert.rejects(checkUpstream({
    dir: UI_DIR,
    ref: '../x',
    fetchText: async () => {
      calls += 1;
      return localText();
    },
  }), /invalid ref/);
  assert.equal(calls, 0);
});

test('checkUpstream passes when the injected text equals the local copy', async () => {
  const text = localText();
  const result = await checkUpstream({ dir: UI_DIR, fetchText: async () => text });
  assert.equal(result.ok, true);
  assert.equal(result.local, result.upstream);
});

test('checkUpstream fails without throwing when the injected text differs', async () => {
  const result = await checkUpstream({
    dir: UI_DIR,
    fetchText: async () => `${localText()}/* drift */\n`,
  });
  assert.equal(result.ok, false);
  assert.notEqual(result.local, result.upstream);
});

test('checkUpstream throws when fetchText rejects', async () => {
  await assert.rejects(
    checkUpstream({
      dir: UI_DIR,
      fetchText: async () => {
        throw new Error('boom');
      },
    }),
    /boom/,
  );
});

test('checkUpstream throws on a non-OK fetch result', async () => {
  await assert.rejects(
    checkUpstream({ dir: UI_DIR, fetchText: async () => ({ ok: false, status: 404 }) }),
    /404/,
  );
});

test('checkUpstream rejects an empty upstream body', async () => {
  for (const body of ['', Buffer.alloc(0), { ok: true, text: async () => '' },
    { ok: true, arrayBuffer: async () => new ArrayBuffer(0) }]) {
    await assert.rejects(
      checkUpstream({ dir: UI_DIR, fetchText: async () => body }),
      { message: 'upstream tokens.css is empty' },
    );
  }
});

test('update rejects an empty upstream body without changing either file', async () => {
  const dir = scratchCopy();
  const cssBefore = readFileSync(join(dir, 'tokens.css'));
  const lockBefore = readFileSync(join(dir, 'tokens.lock.json'));
  for (const body of ['', Buffer.alloc(0), { ok: true, text: async () => '' },
    { ok: true, arrayBuffer: async () => new ArrayBuffer(0) }]) {
    await assert.rejects(
      update({ dir, sha: 'a'.repeat(40), fetchText: async () => body }),
      { message: 'upstream tokens.css is empty' },
    );
    assert.deepEqual(readFileSync(join(dir, 'tokens.css')), cssBefore);
    assert.deepEqual(readFileSync(join(dir, 'tokens.lock.json')), lockBefore);
  }
});

test('update writes a byte-identical copy and a matching lock', async () => {
  const dir = scratchCopy();
  const sha = 'a'.repeat(40);
  const text = localText();
  const next = await update({ dir, sha, fetchText: async () => text });
  assert.equal(readFileSync(join(dir, 'tokens.css'), 'utf8'), text);
  assert.equal(next.commit, sha);
  assert.equal(next.sha256, sha256Hex(Buffer.from(text, 'utf8')));
  assert.equal(checkLocal({ dir }).ok, true);
  const lockRaw = readFileSync(join(dir, 'tokens.lock.json'), 'utf8');
  assert.deepEqual(Object.keys(JSON.parse(lockRaw)), ['source', 'path', 'commit', 'sha256']);
  assert.ok(lockRaw.endsWith('\n'));
});

test('update rejects a sha that is not 40 hex chars', async () => {
  const dir = scratchCopy();
  for (const bad of ['xyz', 'A'.repeat(40), 'a'.repeat(39), '']) {
    await assert.rejects(update({ dir, sha: bad, fetchText: async () => '' }), /invalid sha/);
  }
});

// --- launcher page guards (read the real files) ---
// The launcher is a Vite + React app: index.html is the entry, source lives
// in src/, and tokens.css is bundled via an @import (the file itself stays
// byte-identical in place). These guards carry the old connect-page intent:
// every colour in the page comes from a dashboard token.

import { readdirSync } from 'node:fs';

function launcherSources() {
  // Every file that ships a colour into the bundle, minus tokens.css itself.
  const roots = [join(UI_DIR, 'src'), join(UI_DIR, 'index.html'), join(UI_DIR, 'vite.config.ts')];
  const out = [];
  const walk = (path) => {
    const stat = lstatSync(path);
    if (stat.isDirectory()) {
      for (const entry of readdirSync(path)) walk(join(path, entry));
    } else if (/\.(tsx?|css|html)$/.test(path) && !path.endsWith('tokens.css')) {
      out.push(path);
    }
  };
  for (const root of roots) {
    if (existsSync(root)) walk(root);
  }
  assert.ok(out.length > 0, 'launcher sources should exist under tauri/ui');
  return out;
}

test('index.html mounts the React launcher and no longer links the deleted page', () => {
  const html = readFileSync(join(UI_DIR, 'index.html'), 'utf8');
  assert.ok(html.includes('/src/main.tsx'), 'index.html should load the Vite entry');
  assert.ok(html.includes('id="root"'), 'index.html should mount on #root');
  assert.equal(html.includes('connect.css'), false, 'connect.css was deleted');
  assert.equal(html.includes('connect.js'), false, 'connect.js was deleted');
  const indexCss = readFileSync(join(UI_DIR, 'src/index.css'), 'utf8');
  assert.ok(
    indexCss.includes('@import "../tokens.css"'),
    'src/index.css should bundle the vendored tokens.css',
  );
});

test('launcher sources contain no hex colour and no rgb()/hsl() literal', () => {
  for (const path of launcherSources()) {
    const text = readFileSync(path, 'utf8');
    assert.equal(/#[0-9a-fA-F]{3,8}\b/.test(text), false, `${path}: found a hex colour literal`);
    assert.equal(/(?:rgb|hsl)a?\(/i.test(text), false, `${path}: found an rgb()/hsl() literal`);
  }
});

function darkRootTokens() {
  const css = readFileSync(join(UI_DIR, 'tokens.css'), 'utf8');
  const block = css.match(/:root,html\[data-theme="dark"\]\{([\s\S]*?)\}/);
  assert.ok(block, 'tokens.css should declare :root,html[data-theme="dark"]');
  const vars = new Map();
  for (const [, name, value] of block[1].matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)) {
    vars.set(name, value.trim());
  }
  return vars;
}

test('every var(--name) used by the launcher resolves to a declared token', () => {
  // shadcn aliases (--background, --primary, ...) are defined on :root in
  // src/index.css and must themselves point only at dashboard tokens.
  const indexCss = readFileSync(join(UI_DIR, 'src/index.css'), 'utf8');
  const shadcnRoot = indexCss.match(/:root\s*\{([\s\S]*?)\}/);
  assert.ok(shadcnRoot, 'src/index.css should define the shadcn :root aliases');
  const aliases = new Map();
  for (const [, name, value] of shadcnRoot[1].matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)) {
    aliases.set(name, value.trim());
  }
  assert.ok(aliases.size > 0, 'src/index.css should define shadcn aliases');
  const declared = darkRootTokens();
  for (const [name, value] of aliases) {
    for (const ref of value.matchAll(/var\(--([\w-]+)\)/g)) {
      assert.ok(declared.has(ref[1]), `alias --${name} points at undeclared --${ref[1]}`);
    }
  }
  const used = new Set();
  for (const path of launcherSources()) {
    const text = readFileSync(path, 'utf8');
    for (const m of text.matchAll(/var\(--([\w-]+)\)/g)) used.add(m[1]);
  }
  assert.ok(used.size > 0, 'launcher sources should use tokens');
  for (const name of used) {
    assert.ok(
      declared.has(name) || aliases.has(name),
      `var(--${name}) is neither a dashboard token nor a shadcn alias`,
    );
  }
});

function hexToRgb(hex) {
  const m = hex.match(/^#([0-9a-fA-F]{6})$/);
  assert.ok(m, `expected a 6-digit hex colour, got ${hex}`);
  const n = Number.parseInt(m[1], 16);
  return [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff];
}

function luminance([r, g, b]) {
  const linear = (c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

function contrast(fgHex, bgHex) {
  const [l1, l2] = [luminance(hexToRgb(fgHex)), luminance(hexToRgb(bgHex))].sort((a, b) => b - a);
  return (l1 + 0.05) / (l2 + 0.05);
}

test('text/background token pairs reach 4.5:1 (WCAG)', () => {
  const tokens = darkRootTokens();
  const pairs = [
    ['text-primary', 'surface'],
    ['text-secondary', 'surface'],
    ['text-secondary', 'bg'],
    ['text-primary', 'bg'],
    ['on-selection', 'selection'],
    ['error', 'surface'],
  ];
  for (const [fg, bg] of pairs) {
    const ratio = contrast(tokens.get(fg), tokens.get(bg));
    assert.ok(ratio >= 4.5, `--${fg} on --${bg} is ${ratio.toFixed(2)}:1, want >= 4.5:1`);
  }
});

// An unlayered `button, input { color: ... }` rule beats Tailwind's layered
// utilities (unlayered author styles win over layered ones), which broke the
// primary button's text color. The control reset must live in @layer base.
function stripAtLayerBase(css) {
  let out = '';
  let i = 0;
  while (i < css.length) {
    const at = css.indexOf('@layer', i);
    if (at === -1) {
      out += css.slice(i);
      break;
    }
    if (!/^@layer\s+base\b/.test(css.slice(at))) {
      out += css.slice(i, at + '@layer'.length);
      i = at + '@layer'.length;
      continue;
    }
    // Keep everything before the base block: an unlayered rule placed
    // before @layer base must still be reported.
    out += css.slice(i, at);
    const open = css.indexOf('{', at);
    if (open === -1) {
      out += css.slice(at);
      break;
    }
    let depth = 0;
    let j = open;
    for (; j < css.length; j++) {
      if (css[j] === '{') depth += 1;
      else if (css[j] === '}') {
        depth -= 1;
        if (depth === 0) break;
      }
    }
    i = j + 1;
  }
  return out;
}

function hasUnlayeredControlColor(css) {
  const bare = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const text = stripAtLayerBase(bare);
  for (const m of text.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!/(^|[^\w-])(button|input)([^\w-]|$)/.test(m[1])) continue;
    if (/(^|;)\s*color\s*:/.test(m[2])) return true;
  }
  return false;
}

test('no unlayered button/input rule sets color (Tailwind utilities must win)', () => {
  const css = readFileSync(join(UI_DIR, 'src/index.css'), 'utf8');
  assert.equal(hasUnlayeredControlColor(css), false, 'src/index.css sets color on button/input outside @layer base');
  // Negative control: the old unlayered reset must be caught.
  assert.equal(
    hasUnlayeredControlColor('button,\ninput {\n  font: inherit;\n  color: inherit;\n}'),
    true,
    'the checker should flag the old unlayered button/input color rule',
  );
  // An unlayered rule before a base block must be kept and reported.
  assert.equal(
    hasUnlayeredControlColor(
      'button, input {\n  color: inherit;\n}\n@layer base {\n  button, input {\n    font: inherit;\n  }\n}',
    ),
    true,
    'the checker should flag an unlayered button/input rule placed before a base block',
  );
  // An unlayered rule after a base block must be reported too.
  assert.equal(
    hasUnlayeredControlColor(
      '@layer base {\n  button, input {\n    font: inherit;\n  }\n}\nbutton, input {\n  color: inherit;\n}',
    ),
    true,
    'the checker should flag an unlayered button/input rule placed after a base block',
  );
  // A color rule inside @layer base stays silent.
  assert.equal(
    hasUnlayeredControlColor('@layer base {\n  button, input {\n    color: inherit;\n  }\n}'),
    false,
    'a button/input color rule inside @layer base should not be flagged',
  );
});
