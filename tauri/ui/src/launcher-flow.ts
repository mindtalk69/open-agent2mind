// Plain launcher connection logic: no React, no window access. App.tsx owns
// all state and effects; these helpers build the exact `connect` request
// from either the live form or a saved record, so the auto-connect path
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

export interface AutoConnectDeps {
  getSavedServer: () => Promise<SavedServer | null>;
  connect: (args: ConnectArgs) => Promise<unknown>;
  isManual: () => boolean;
  interacted: () => boolean;
  onLoaded?: (saved: SavedServer | null) => void;
}

// Loads the saved record once and returns it. The form fill runs first via
// onLoaded (synchronously, before `connect`), so a pending auto-connect
// already shows the saved tab and fields. When launched without ?manual=1
// and the user has not typed yet, starts the initial connection from the
// saved record itself (never from React state) exactly once. A rejected
// lookup propagates without calling `onLoaded` or `connect`.
export async function autoConnect(deps: AutoConnectDeps): Promise<SavedServer | null> {
  const saved = await deps.getSavedServer();
  deps.onLoaded?.(saved);
  if (saved && (saved.tunnel || saved.server) && !deps.isManual() && !deps.interacted()) {
    await deps.connect(connectArgs(savedToForm(saved)));
  }
  return saved;
}
