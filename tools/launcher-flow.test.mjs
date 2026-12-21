// Tests for tauri/ui/src/launcher-flow.ts (plain logic, no React): the
// launcher waits for the user to click Connect; loadSaved only fills the
// form via onLoaded and never connects.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { loadSaved, connectArgs, savedToForm } from '../tauri/ui/src/launcher-flow.ts';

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

test('direct record fills via onLoaded once and makes zero connect calls', async () => {
  let loaded = 0;
  let seen = null;
  const returned = await loadSaved({
    getSavedServer: async () => DIRECT_SAVED,
    onLoaded: (saved) => {
      loaded += 1;
      seen = saved;
    },
  });
  assert.deepEqual(returned, DIRECT_SAVED);
  assert.equal(loaded, 1);
  assert.deepEqual(seen, DIRECT_SAVED);
});

test('tunnel record fills via onLoaded once and makes zero connect calls', async () => {
  let loaded = 0;
  let seen = null;
  const returned = await loadSaved({
    getSavedServer: async () => SSH_SAVED,
    onLoaded: (saved) => {
      loaded += 1;
      seen = saved;
    },
  });
  assert.deepEqual(returned, SSH_SAVED);
  assert.equal(loaded, 1);
  assert.deepEqual(seen, SSH_SAVED);
});

test('null record resolves null and still calls onLoaded once', async () => {
  let loaded = 0;
  let seen = 'unset';
  const returned = await loadSaved({
    getSavedServer: async () => null,
    onLoaded: (saved) => {
      loaded += 1;
      seen = saved;
    },
  });
  assert.equal(returned, null);
  assert.equal(loaded, 1);
  assert.equal(seen, null);
});

test('rejected lookup propagates without calling onLoaded', async () => {
  let loaded = 0;
  await assert.rejects(
    () =>
      loadSaved({
        getSavedServer: async () => {
          throw new Error('keychain locked');
        },
        onLoaded: () => {
          loaded += 1;
        },
      }),
    /keychain locked/,
  );
  assert.equal(loaded, 0);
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
