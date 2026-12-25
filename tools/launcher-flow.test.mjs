// Tests for tauri/ui/src/launcher-flow.ts (plain logic, no React): the
// launcher waits for the user to click Connect; loadSaved only fills the
// form via onLoaded and never connects.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  loadSaved,
  connectArgs,
  savedToForm,
  localConnectArgs,
  savedConnectArgs,
  savedSubtitle,
  TOKEN_REJECTED,
  isTokenRejected,
  PRIVATE_ADDRESS_HINT,
  normalizePrivateServer,
} from '../tauri/ui/src/launcher-flow.ts';

const DIRECT_SAVED = { server: 'http://mlk-server:7317', tunnel: null };

const LOCAL_SAVED = { server: 'http://127.0.0.1:7317', tunnel: null };

const LOCALHOST_SAVED = { server: 'http://localhost:7317', tunnel: null };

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

test('this-computer choice sends the exact loopback request once', () => {
  assert.deepEqual(localConnectArgs(), {
    server: 'http://127.0.0.1:7317',
    token: '',
    remember: true,
    tunnel: null,
  });
});

test('this-computer retry sends the typed token with the same request', () => {
  assert.deepEqual(localConnectArgs('typed-token'), {
    server: 'http://127.0.0.1:7317',
    token: 'typed-token',
    remember: true,
    tunnel: null,
  });
});

test('saved loopback records are subtitled this computer', () => {
  assert.equal(savedSubtitle(LOCAL_SAVED), 'this computer');
  assert.equal(savedSubtitle(LOCALHOST_SAVED), 'this computer');
});

test('saved plain addresses are private-network only', () => {
  assert.equal(savedSubtitle(DIRECT_SAVED), 'private network only, such as Tailscale');
});

test('saved tunnel records keep the SSH subtitle', () => {
  assert.equal(savedSubtitle(SSH_SAVED), 'via SSH, port 7317');
});

test('saved https records are a direct connection, not an encryption warning', () => {
  assert.equal(
    savedSubtitle({ server: 'https://mlk-server:7317', tunnel: null }),
    'direct connection',
  );
  assert.equal(
    savedSubtitle({ server: 'https://100.64.100.100:7317/', tunnel: null }),
    'direct connection',
  );
});

test('saved [::1] records are this computer', () => {
  assert.equal(savedSubtitle({ server: 'http://[::1]:7317', tunnel: null }), 'this computer');
  assert.equal(savedSubtitle({ server: 'https://[::1]:7317', tunnel: null }), 'this computer');
});

test('saved http loopback records are this computer', () => {
  assert.equal(savedSubtitle({ server: 'http://127.0.0.1:7317', tunnel: null }), 'this computer');
});

test('token-rejected constant matches the Rust 401 message in connect.rs', () => {
  const source = readFileSync(new URL('../crates/a2m-connect/src/connect.rs', import.meta.url), 'utf8');
  assert.ok(source.includes('The token was rejected'), 'connect.rs still returns the exact refused-token text');
  assert.equal(TOKEN_REJECTED, 'The token was rejected');
  assert.ok(isTokenRejected('The token was rejected'));
  assert.ok(!isTokenRejected('invalid token'));
  assert.ok(!isTokenRejected(''));
});

test('private address keeps host and port with and without a scheme', () => {
  assert.equal(normalizePrivateServer('100.64.0.10:7317'), 'http://100.64.0.10:7317');
  assert.equal(normalizePrivateServer('http://100.64.0.10:7317'), 'http://100.64.0.10:7317');
});

test('private address without a port gains 7317, except https keeps its default', () => {
  assert.equal(normalizePrivateServer('100.64.0.10'), 'http://100.64.0.10:7317');
  assert.equal(normalizePrivateServer('http://mlk-server'), 'http://mlk-server:7317');
  assert.equal(normalizePrivateServer('https://mlk-server'), 'https://mlk-server');
  assert.equal(normalizePrivateServer('https://mlk-server:8443'), 'https://mlk-server:8443');
});

test('private address handles bracketed IPv6', () => {
  assert.equal(normalizePrivateServer('http://[::1]:7317'), 'http://[::1]:7317');
  assert.equal(normalizePrivateServer('[::1]:7317'), 'http://[::1]:7317');
  assert.equal(normalizePrivateServer('[::1]'), 'http://[::1]:7317');
});

test('private address rejects non-http(s) input', () => {
  assert.equal(normalizePrivateServer(''), null);
  assert.equal(normalizePrivateServer('   '), null);
  assert.equal(normalizePrivateServer('ftp://mlk-server:21'), null);
  assert.equal(normalizePrivateServer('not a host'), null);
  assert.equal(normalizePrivateServer('http://'), null);
  assert.equal(PRIVATE_ADDRESS_HINT, 'Enter an address like 100.64.0.10:7317');
});

for (const [input, expected] of [
  ['100.64.0.10:80', 'http://100.64.0.10'],
  ['http://100.64.0.10:80', 'http://100.64.0.10'],
  ['[fd7a::1]:80', 'http://[fd7a::1]'],
]) {
  test(`private address preserves explicit port 80: ${input}`, () => {
    assert.equal(normalizePrivateServer(input), expected);
  });
}

for (const input of [
  'https:/100.64.0.10',
  'http:/x',
  'https:100.64.0.10',
  'http:x',
  'ftp:/x',
  'ftp://x',
  'user@host',
  'http://user:password@host',
  'https://user@host',
]) {
  test(`private address rejects malformed schemes and credentials: ${input}`, () => {
    assert.equal(normalizePrivateServer(input), null);
  });
}

for (const [input, expected] of [
  ['mlk-server:7317', 'http://mlk-server:7317'],
  ['mlk-server', 'http://mlk-server:7317'],
  ['100.64.0.10', 'http://100.64.0.10:7317'],
  ['[fd7a::1]:7317', 'http://[fd7a::1]:7317'],
]) {
  test(`private address still accepts a bare host: ${input}`, () => {
    assert.equal(normalizePrivateServer(input), expected);
  });
}

test('saved card connects from the same record, retry adds the typed token', () => {
  assert.deepEqual(savedConnectArgs(LOCAL_SAVED), {
    server: 'http://127.0.0.1:7317',
    token: '',
    remember: true,
    tunnel: null,
  });
  assert.deepEqual(savedConnectArgs(DIRECT_SAVED, 'typed-token'), {
    server: 'http://mlk-server:7317',
    token: 'typed-token',
    remember: true,
    tunnel: null,
  });
  assert.deepEqual(savedConnectArgs(SSH_SAVED, 'typed-token'), {
    server: '',
    token: 'typed-token',
    remember: true,
    tunnel: { ...SSH_SAVED.tunnel },
  });
});
