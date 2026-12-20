// Tests for tauri/ui/src/launcher-flow.ts (plain logic, no React): the
// auto-connect request must be built from the saved record itself, never
// from form state, and must fire exactly once.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { autoConnect, connectArgs, savedToForm } from '../tauri/ui/src/launcher-flow.ts';

const DIRECT_SAVED = { server: 'http://mlk-server:7317', tunnel: null };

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

function harness({ saved = null, fail = false, manual = false, interacted = false } = {}) {
  const calls = [];
  const deps = {
    getSavedServer: fail
      ? async () => { throw new Error('keychain locked'); }
      : async () => saved,
    connect: async (args) => { calls.push(args); },
    isManual: () => manual,
    interacted: () => interacted,
  };
  return { calls, deps };
}

test('saved direct record produces exactly one connect call with the saved address', async () => {
  const { calls, deps } = harness({ saved: DIRECT_SAVED });
  const returned = await autoConnect(deps);
  assert.deepEqual(returned, DIRECT_SAVED);
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0], {
    server: 'http://mlk-server:7317',
    token: '',
    remember: true,
    tunnel: null,
  });
});

test('saved SSH record produces exactly one connect call with the tunnel settings', async () => {
  const { calls, deps } = harness({ saved: SSH_SAVED });
  const returned = await autoConnect(deps);
  assert.deepEqual(returned, SSH_SAVED);
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0], {
    server: '',
    token: '',
    remember: true,
    tunnel: {
      host: 'mlk-server',
      user: 'agent',
      key_path: '~/.ssh/id_ed25519',
      remote_port: 7317,
      ssh_port: 2222,
    },
  });
});

test('?manual=1 loads the saved record without connecting', async () => {
  const { calls, deps } = harness({ saved: DIRECT_SAVED, manual: true });
  const returned = await autoConnect(deps);
  assert.deepEqual(returned, DIRECT_SAVED);
  assert.equal(calls.length, 0);
});

test('user input before the lookup lands stops the late auto-connect', async () => {
  const { calls, deps } = harness({ saved: DIRECT_SAVED, interacted: true });
  const returned = await autoConnect(deps);
  assert.deepEqual(returned, DIRECT_SAVED);
  assert.equal(calls.length, 0);
});

test('a rejected saved-server lookup never connects', async () => {
  const { calls, deps } = harness({ fail: true });
  await assert.rejects(() => autoConnect(deps), /keychain locked/);
  assert.equal(calls.length, 0);
});

test('no saved record means no connect call', async () => {
  const { calls, deps } = harness({ saved: null });
  assert.equal(await autoConnect(deps), null);
  assert.equal(calls.length, 0);
});

test('connectArgs builds the manual-submit request from the live form', () => {
  assert.deepEqual(
    connectArgs({
      mode: 'direct',
      server: 'http://mlk-server:7317',
      host: '',
      user: '',
      keyPath: '',
      remotePort: '7317',
      sshPort: '22',
      token: 'typed-token',
      remember: false,
    }),
    {
      server: 'http://mlk-server:7317',
      token: 'typed-token',
      remember: false,
      tunnel: null,
    },
  );
});

test('savedToForm leaves the token empty so Rust uses the keychain copy', () => {
  assert.equal(savedToForm(DIRECT_SAVED).token, '');
  assert.equal(savedToForm(SSH_SAVED).token, '');
});

test('onLoaded runs once and before connect for a saved direct record', async () => {
  const order = [];
  const calls = [];
  let loaded = 0;
  const deps = {
    getSavedServer: async () => DIRECT_SAVED,
    connect: async (args) => {
      order.push('connect');
      calls.push(args);
    },
    isManual: () => false,
    interacted: () => false,
    onLoaded: (saved) => {
      loaded += 1;
      order.push('onLoaded');
      assert.deepEqual(saved, DIRECT_SAVED);
    },
  };
  const returned = await autoConnect(deps);
  assert.deepEqual(returned, DIRECT_SAVED);
  assert.equal(loaded, 1);
  assert.deepEqual(order, ['onLoaded', 'connect']);
  assert.equal(calls.length, 1);
});

test('onLoaded runs once and before connect for a saved SSH record', async () => {
  const order = [];
  let loaded = 0;
  const deps = {
    getSavedServer: async () => SSH_SAVED,
    connect: async () => {
      order.push('connect');
    },
    isManual: () => false,
    interacted: () => false,
    onLoaded: (saved) => {
      loaded += 1;
      order.push('onLoaded');
      assert.deepEqual(saved, SSH_SAVED);
    },
  };
  await autoConnect(deps);
  assert.equal(loaded, 1);
  assert.deepEqual(order, ['onLoaded', 'connect']);
});

test('onLoaded still runs once when manual mode skips the connect', async () => {
  const order = [];
  const deps = {
    getSavedServer: async () => DIRECT_SAVED,
    connect: async () => {
      order.push('connect');
    },
    isManual: () => true,
    interacted: () => false,
    onLoaded: () => {
      order.push('onLoaded');
    },
  };
  await autoConnect(deps);
  assert.deepEqual(order, ['onLoaded']);
});

test('a rejected saved-server lookup calls neither onLoaded nor connect', async () => {
  const order = [];
  const deps = {
    getSavedServer: async () => {
      throw new Error('keychain locked');
    },
    connect: async () => {
      order.push('connect');
    },
    isManual: () => false,
    interacted: () => false,
    onLoaded: () => {
      order.push('onLoaded');
    },
  };
  await assert.rejects(() => autoConnect(deps), /keychain locked/);
  assert.deepEqual(order, []);
});
