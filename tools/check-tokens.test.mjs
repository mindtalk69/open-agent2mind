// Tests for tools/check-tokens.mjs. No network: upstream fetches are injected.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkLocal, checkUpstream, sha256Hex, update } from './check-tokens.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const UI_DIR = join(ROOT, 'tauri/ui');
const SCRIPT = join(ROOT, 'tools/check-tokens.mjs');

function scratchCopy() {
  const dir = mkdtempSync(join(tmpdir(), 'check-tokens-'));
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

  const run = spawnSync(process.execPath, [SCRIPT, '--dir', dir], { encoding: 'utf8' });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /local check failed/);
  assert.match(run.stderr, /resync: node tools\/check-tokens\.mjs --update /);
});

test('an intact scratch copy passes the CLI with exit 0', () => {
  const dir = scratchCopy();
  const run = spawnSync(process.execPath, [SCRIPT, '--dir', dir], { encoding: 'utf8' });
  assert.equal(run.status, 0);
  assert.match(run.stdout, /tokens ok/);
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

// --- connect page guards (read the real files) ---

test('index.html links tokens.css before connect.css', () => {
  const html = readFileSync(join(UI_DIR, 'index.html'), 'utf8');
  const tokensAt = html.indexOf('href="tokens.css"');
  const connectAt = html.indexOf('href="connect.css"');
  assert.ok(tokensAt !== -1, 'index.html should link tokens.css');
  assert.ok(connectAt !== -1, 'index.html should link connect.css');
  assert.ok(tokensAt < connectAt, 'tokens.css must come first');
});

test('connect.css contains no hex colour and no rgb()/hsl() literal', () => {
  const css = readFileSync(join(UI_DIR, 'connect.css'), 'utf8');
  assert.equal(/#[0-9a-fA-F]{3,8}\b/.test(css), false, 'found a hex colour literal');
  assert.equal(/(?:rgb|hsl)a?\(/i.test(css), false, 'found an rgb()/hsl() literal');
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

test('every var(--name) used in connect.css is declared in the dark root', () => {
  const css = readFileSync(join(UI_DIR, 'connect.css'), 'utf8');
  const used = new Set([...css.matchAll(/var\(--([\w-]+)\)/g)].map((m) => m[1]));
  assert.ok(used.size > 0, 'connect.css should use tokens');
  const declared = darkRootTokens();
  for (const name of used) {
    assert.ok(declared.has(name), `var(--${name}) is not declared in the dark root`);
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

test('text/background pairs used by connect.css reach 4.5:1 (WCAG)', () => {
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
