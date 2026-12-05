// Generates live-feed wire fixtures from agent2mind's own live-state.mjs, so the Rust
// types in crates/a2m-api are tested against real output rather than prose.
// Usage: node tools/gen-live-fixtures.mjs [path-to-agent2mind]   (default ~/projects/agent2mind)
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { homedir } from 'node:os';
import { pathToFileURL, fileURLToPath } from 'node:url';

const src = resolve(process.argv[2] || join(homedir(), 'projects/agent2mind'));
const { createLiveFeed, normalizeDispatchTask } = await import(pathToFileURL(join(src, 'src/live-state.mjs')));
const out = join(fileURLToPath(new URL('.', import.meta.url)), '../crates/a2m-api/tests/fixtures');
const fixedNow = () => new Date('2026-12-06T10:00:00Z');

const run = (over = {}) => ({
  id: 'proj/agent-pi-fix@2026-12-06T10:00:00+07:00', project: 'proj', worktree: 'agent-pi-fix',
  agent: 'pi', state: 'running', base: 'main', started: '2026-12-06T10:00:00+07:00', finished: null,
  exit: null, commits: null, terminal: false,
  log: { phase: 'agent', at: '2026-12-06T10:00:01+07:00', bytes: 120, mtime: '2026-12-06T10:01:00+07:00' },
  ...over
});
const availability = { id: 'pi', availability: 'ready', readiness: 'ready', dispatchable: true, model: 'grok-4.7', lane: 'tests', source: 'machine scan' };

let tasks = [normalizeDispatchTask(run({ state: 'queued', started: null, log: null }))];
let coordination = { observed: false };
let fail = false;
const feed = createLiveFeed({
  source: 'dispatch', pollMs: 60_000, bootId: '00000000-0000-4000-8000-000000000001', now: fixedNow,
  collect: async () => { if (fail) throw new Error('source unavailable'); return { tasks, availability: [availability], coordination }; }
});
const messages = [];
feed.subscribe((m) => messages.push(m));
const snapshot = await feed.ready();

tasks = [normalizeDispatchTask(run({ state: 'done', terminal: true, exit: 0, commits: 2, finished: '2026-12-06T10:05:00+07:00' }))];
coordination = { observed: true, recent: [{ id: 'c1', type: 'objective.submitted', project: 'proj', at: '2026-12-06T10:00:00Z' }] };
await feed.refresh();
fail = true;
await feed.refresh();
fail = false;
await feed.refresh();
const heartbeat = feed.heartbeatMessage();
feed.stop();

const byType = (t) => messages.find((m) => m.type === t);
const write = (name, value) => writeFileSync(join(out, name), JSON.stringify(value, null, 2) + '\n');
write('snapshot.json', snapshot);
write('patch.json', byType('patch'));
write('connection.json', byType('connection'));
write('reconnected.json', messages.find((m) => m.type === 'snapshot' && m.reason === 'reconnected'));
write('heartbeat.json', heartbeat);
// The exact envelopes server.mjs builds around a snapshot (stream first event; /api/live/state fallback).
const snap = feed.snapshot();
write('sse-initial-snapshot.json', { type: 'snapshot', seq: snap.seq, revision: snap.revision, snapshot: { ...snap, missed: { from: 1, to: 1, updates: 1 } } });
write('state-snapshot.json', { kind: 'snapshot', snapshot: { ...snap, missed: null } });
// patchesAfter(1) spans the patch and connection messages (seq 2-3) before the seq-4 re-snapshot breaks the run.
const replay = feed.patchesAfter(1, feed.bootId) ?? messages.filter((m) => m.seq === 2 || m.seq === 3);
write('state-patches.json', { kind: 'patches', source: 'dispatch', bootId: feed.bootId, seq: 3, revision: 3, lastSyncAt: feed.lastSyncAt, messages: replay });
console.log('wrote fixtures to', out, 'from', src, 'types:', messages.map((m) => m.type).join(','));
