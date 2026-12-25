// Plain launcher connection logic: no React, no window access. App.tsx owns
// all state and effects; these helpers build the exact `connect` request
// from either the live form or a saved record, so the click handler
// never reads a stale state closure.
import type { ConnectArgs, SavedServer } from "./tauri";

export interface LauncherForm {
  mode: "direct" | "ssh";
  server: string;
  host: string;
  user: string;
  keyPath: string;
  remotePort: string;
  sshPort: string;
  token: string;
  remember: boolean;
}

// The address the "This computer" choice connects to. It is fixed: this
// page never offers a free address field, so the token cannot leak to
// another machine over unencrypted HTTP.
export const LOCAL_SERVER = "http://127.0.0.1:7317";

// The exact Rust message for a refused token (a 401 in
// `crates/a2m-connect/src/connect.rs`). The launcher shows the token field
// only for this error; every other error keeps the raw text visible but
// offers a token-free retry instead.
export const TOKEN_REJECTED = "The token was rejected";

export function isTokenRejected(error: string): boolean {
  return error === TOKEN_REJECTED;
}

// Hint shown beside the private-network address field when it does not
// parse as an http(s) address. No `connect` call is made in that case.
export const PRIVATE_ADDRESS_HINT = "Enter an address like 100.64.0.10:7317";

// Normalize what the user typed into the private-network address field to
// the `server` the `connect` command expects. A missing scheme means
// `http://`; a missing port means 7317, except for `https://`, which keeps
// its default. Returns null when the input is not a valid http(s) address.
export function normalizePrivateServer(input: string): string | null {
  const trimmed = input.trim();
  if (!trimmed || /\s/.test(trimmed)) return null;
  const withScheme = /^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(trimmed)
    ? trimmed
    : `http://${trimmed}`;
  const authority = withScheme.slice(withScheme.indexOf("://") + 3).split(/[/?#]/, 1)[0];
  // Require a host (bracketed for IPv6) and an optional numeric port.
  // This rejects credentials and malformed schemes before URL can repair them.
  if (!/^(?:\[[^\]]+\]|[^:[\]@]+)(?::\d+)?$/.test(authority)) return null;
  // URL removes an explicit default port, so check the typed authority.
  const hasPort = /:\d+$/.test(authority);
  let url: URL;
  try {
    url = new URL(withScheme);
  } catch {
    return null;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return null;
  if (!url.hostname) return null;
  if (!hasPort && url.protocol === "http:") {
    url.port = "7317";
  }
  return url.origin;
}

// The exact request the "This computer" choice sends: an empty token means
// "use the saved one", exactly like the manual form.
export function localConnectArgs(token = ""): ConnectArgs {
  return {
    server: LOCAL_SERVER,
    token,
    remember: true,
    tunnel: null,
  };
}

// The exact request for a saved record, with a caller-supplied token. The
// card connects with an empty token (the OS keychain copy); after a failure
// the retry sends the typed token for that same record.
export function savedConnectArgs(saved: SavedServer, token = ""): ConnectArgs {
  if (saved.tunnel) {
    return {
      server: "",
      token,
      remember: true,
      tunnel: { ...saved.tunnel },
    };
  }
  return {
    server: saved.server,
    token,
    remember: true,
    tunnel: null,
  };
}

// Subtitle for a saved record on the welcome-back card. A loopback address
// is "this computer"; any other plain http address still connects from the
// card but is only safe over a private network, while a non-loopback https
// address is a direct connection.
export function savedSubtitle(saved: SavedServer): string {
  if (saved.tunnel) {
    return `via SSH, port ${saved.tunnel.remote_port}`;
  }
  let protocol = "";
  let host = "";
  try {
    const url = new URL(saved.server);
    protocol = url.protocol.toLowerCase();
    host = url.hostname.toLowerCase();
  } catch {
    // An unparseable address is not a known loopback: warn, like any other
    // plain address.
  }
  // URL keeps the brackets on a literal IPv6 loopback; match it bare.
  const bare = host.replace(/^\[/, "").replace(/\]$/, "");
  if (bare === "127.0.0.1" || bare === "localhost" || bare === "::1") {
    return "this computer";
  }
  if (protocol === "https:") {
    return "direct connection";
  }
  return "private network only, such as Tailscale";
}

// The exact request object the previous page sent to `connect`: an empty
// server means "tunnel mode", and an empty token means "use the saved one".
export function connectArgs(form: LauncherForm): ConnectArgs {
  const ssh = form.mode === "ssh";
  return {
    server: ssh ? "" : form.server,
    token: form.token,
    remember: form.remember,
    tunnel: ssh
      ? {
          host: form.host,
          user: form.user,
          key_path: form.keyPath || null,
          remote_port: Number(form.remotePort),
          ssh_port: Number(form.sshPort),
        }
      : null,
  };
}

// Form fields for a saved record (direct or tunnel). The token stays in the
// OS keychain, so it is always empty here. Untouched fields fall back to the
// same defaults the form starts with.
export function savedToForm(saved: SavedServer): LauncherForm {
  if (saved.tunnel) {
    return {
      mode: "ssh",
      server: "",
      host: saved.tunnel.host,
      user: saved.tunnel.user,
      keyPath: saved.tunnel.key_path ?? "",
      remotePort: String(saved.tunnel.remote_port),
      sshPort: String(saved.tunnel.ssh_port),
      token: "",
      remember: true,
    };
  }
  return {
    mode: "direct",
    server: saved.server,
    host: "",
    user: "",
    keyPath: "",
    remotePort: "7317",
    sshPort: "22",
    token: "",
    remember: true,
  };
}

export interface LoadSavedDeps {
  getSavedServer: () => Promise<SavedServer | null>;
  onLoaded?: (saved: SavedServer | null) => void;
}

// Loads the saved record once and returns it. The form fill runs via
// onLoaded. The launcher waits for the user to click Connect (or submit the
// form); this helper never connects on its own. A rejected lookup propagates
// without calling `onLoaded`.
export async function loadSaved(deps: LoadSavedDeps): Promise<SavedServer | null> {
  const saved = await deps.getSavedServer();
  deps.onLoaded?.(saved);
  return saved;
}
