// Drift check for the vendored agent2mind design tokens.
//
// The connect page (tauri/ui) reads tauri/ui/tokens.css, a byte-identical copy of
// mindtalk69/agent2mind public/tokens.css at the commit pinned in
// tauri/ui/tokens.lock.json. This script verifies the pair is intact (offline)
// and that the vendored copy still matches agent2mind main (online).
//
// Usage:
//   node tools/check-tokens.mjs                 # offline checkLocal
//   node tools/check-tokens.mjs --upstream      # checkLocal, then checkUpstream
//   node tools/check-tokens.mjs --update <sha>  # re-vendor from commit <sha>
//
// Exit codes: 0 ok; 1 drift; 2 usage error or network failure.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const UPSTREAM_REPO = 'mindtalk69/agent2mind';
export const UPSTREAM_PATH = 'public/tokens.css';
export const SHA_RE = /^[0-9a-f]{40}$/;

export function upstreamUrl(ref) {
  if (ref !== 'main' && !SHA_RE.test(ref)) {
    throw new Error(`invalid ref ${JSON.stringify(ref)}: expected main or 40 lowercase hex chars`);
  }
  return `https://raw.githubusercontent.com/${UPSTREAM_REPO}/${ref}/${UPSTREAM_PATH}`;
}

export function sha256Hex(buffer) {
  return createHash('sha256').update(buffer).digest('hex');
}

function readLock(dir) {
  return JSON.parse(readFileSync(join(dir, 'tokens.lock.json'), 'utf8'));
}

function readLocalBytes(dir) {
  return readFileSync(join(dir, 'tokens.css'));
}

export function checkLocal({ dir }) {
  const lock = readLock(dir);
  const expected = lock.sha256;
  const bytes = readLocalBytes(dir);
  const actual = sha256Hex(bytes);
  return { ok: bytes.length > 0 && actual === expected, expected, actual };
}

// Default fetchText: global fetch with 3 attempts (1 s then 2 s waits).
// Resolves to the response body text; a non-200 or network error rejects.
async function defaultFetchText(url) {
  let lastError;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const res = await fetch(url);
      if (!res.ok) throw new Error(`fetch ${url} failed: HTTP ${res.status}`);
      return await res.text();
    } catch (err) {
      lastError = err;
      if (attempt < 3) await sleep(attempt === 1 ? 1000 : 2000);
    }
  }
  throw lastError;
}

// Accept what tests inject (a string) as well as what fetch returns
// (a Response-like with ok/text()/arrayBuffer()).
async function fetchUpstreamBytes(fetchText, url) {
  const res = await fetchText(url);
  let bytes;
  if (typeof res === 'string') {
    bytes = Buffer.from(res, 'utf8');
  } else if (res instanceof Uint8Array) {
    bytes = Buffer.from(res);
  } else if (res && typeof res === 'object') {
    if ('ok' in res && !res.ok) {
      throw new Error(`fetch ${url} failed: HTTP ${res.status}`);
    }
    if (typeof res.arrayBuffer === 'function') bytes = Buffer.from(await res.arrayBuffer());
    else if (typeof res.text === 'function') bytes = Buffer.from(await res.text(), 'utf8');
  }
  if (!bytes) throw new Error(`fetchText returned an unsupported value for ${url}`);
  if (bytes.length === 0) throw new Error('upstream tokens.css is empty');
  return bytes;
}

export async function checkUpstream({ dir, fetchText = defaultFetchText, ref = 'main' }) {
  const local = sha256Hex(readLocalBytes(dir));
  const upstreamBytes = await fetchUpstreamBytes(fetchText, upstreamUrl(ref));
  const upstream = sha256Hex(upstreamBytes);
  return { ok: local === upstream, local, upstream };
}

export async function update({ dir, sha, fetchText = defaultFetchText }) {
  if (!SHA_RE.test(sha ?? '')) {
    throw new Error(`invalid sha ${JSON.stringify(sha)}: expected 40 lowercase hex chars`);
  }
  const bytes = await fetchUpstreamBytes(fetchText, upstreamUrl(sha));
  writeFileSync(join(dir, 'tokens.css'), bytes);
  let lock = {};
  try {
    lock = readLock(dir);
  } catch {
    lock = {};
  }
  const next = {
    source: lock.source ?? UPSTREAM_REPO,
    path: lock.path ?? UPSTREAM_PATH,
    commit: sha,
    sha256: sha256Hex(bytes),
  };
  writeFileSync(join(dir, 'tokens.lock.json'), `${JSON.stringify(next, null, 2)}\n`);
  return next;
}

const DEFAULT_DIR = fileURLToPath(new URL('../tauri/ui/', import.meta.url));

function usage() {
  return [
    'usage:',
    '  node tools/check-tokens.mjs',
    '  node tools/check-tokens.mjs --upstream',
    '  node tools/check-tokens.mjs --update <40-hex-sha>',
  ].join('\n');
}

async function main(argv) {
  const dir = DEFAULT_DIR;
  let mode = 'local';
  let updateSha;
  const args = [...argv];
  while (args.length > 0) {
    const arg = args.shift();
    if (arg === '--upstream') {
      if (mode !== 'local') {
        console.error(`tokens error: --upstream cannot be combined with --update\n${usage()}`);
        process.exitCode = 2;
        return;
      }
      mode = 'upstream';
    } else if (arg === '--update') {
      if (mode !== 'local') {
        console.error(`tokens error: --update cannot be combined with --upstream\n${usage()}`);
        process.exitCode = 2;
        return;
      }
      updateSha = args.shift();
      if (!updateSha) {
        console.error(`tokens error: --update needs a 40-hex-char commit sha\n${usage()}`);
        process.exitCode = 2;
        return;
      }
      mode = 'update';
    } else {
      console.error(`tokens error: unknown argument ${JSON.stringify(arg)}\n${usage()}`);
      process.exitCode = 2;
      return;
    }
  }

  if (mode === 'update') {
    try {
      const next = await update({ dir, sha: updateSha });
      console.log(`tokens updated: ${UPSTREAM_REPO}@${next.commit} sha256=${next.sha256}`);
    } catch (err) {
      console.error(`tokens error: ${err.message}`);
      process.exitCode = 2;
    }
    return;
  }

  let local;
  try {
    local = checkLocal({ dir });
  } catch (err) {
    console.error(`tokens error: local check failed to run: ${err.message}`);
    process.exitCode = 2;
    return;
  }
  if (!local.ok) {
    let commit = '(unreadable)';
    try {
      commit = readLock(dir).commit;
    } catch {
      // Keep the lock-read failure out of the way; the hashes say enough.
    }
    console.error(
      [
        'tokens drift: local check failed (tokens.css does not match tokens.lock.json)',
        `expected (tokens.lock.json sha256): ${local.expected}`,
        `actual (tauri/ui/tokens.css sha256): ${local.actual}`,
        `upstream commit in lock: ${commit}`,
        `resync: node tools/check-tokens.mjs --update ${commit}`,
      ].join('\n'),
    );
    process.exitCode = 1;
    return;
  }

  if (mode === 'local') {
    console.log(`tokens ok: tauri/ui/tokens.css matches tokens.lock.json (sha256=${local.actual})`);
    return;
  }

  // --upstream: local already passed; compare against agent2mind main.
  let upstream;
  try {
    upstream = await checkUpstream({ dir, ref: 'main' });
  } catch (err) {
    console.error(`tokens error: upstream check failed to run: ${err.message}`);
    process.exitCode = 2;
    return;
  }
  if (!upstream.ok) {
    let commit = '(unreadable)';
    try {
      commit = readLock(dir).commit;
    } catch {
      // Same as above: hashes carry the signal.
    }
    console.error(
      [
        'tokens drift: upstream check failed (vendored copy is stale vs agent2mind main)',
        `local (tauri/ui/tokens.css sha256): ${upstream.local}`,
        `upstream (agent2mind main ${UPSTREAM_PATH} sha256): ${upstream.upstream}`,
        `upstream commit in lock: ${commit}`,
        'resync: node tools/check-tokens.mjs --update <sha-of-agent2mind-main>',
      ].join('\n'),
    );
    process.exitCode = 1;
    return;
  }
  console.log(`tokens ok: vendored copy matches agent2mind main (sha256=${upstream.local})`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main(process.argv.slice(2));
}
