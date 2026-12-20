// Typed IPC contract for the launcher. The page is bundled, so no
// `@tauri-apps/api` package: `withGlobalTauri` is on and the bridge is
// injected by Tauri itself. Prefer the documented global entry point and
// fall back to the internals hook the previous page used.

export interface TunnelSettings {
  host: string;
  user: string;
  key_path: string | null;
  remote_port: number;
  ssh_port: number;
}

export interface SavedServer {
  server: string;
  tunnel: TunnelSettings | null;
}

export interface ConnectArgs {
  server: string;
  token: string;
  remember: boolean;
  tunnel: TunnelSettings | null;
}

declare global {
  interface Window {
    __TAURI__?: { core: { invoke: <T>(cmd: string, args?: unknown) => Promise<T> } };
    __TAURI_INTERNALS__?: { invoke: <T>(cmd: string, args?: unknown) => Promise<T> };
    __OA2M__?: { shell?: boolean; platform?: string };
  }
}

function invoker(): <T>(cmd: string, args?: unknown) => Promise<T> {
  const core = window.__TAURI__?.core?.invoke;
  if (typeof core === "function") {
    return (cmd, args) => core(cmd, args);
  }
  const internals = window.__TAURI_INTERNALS__?.invoke;
  if (typeof internals === "function") {
    return (cmd, args) => internals(cmd, args);
  }
  throw new Error("The Tauri bridge is unavailable in this window");
}

export function invoke<T>(cmd: string, args?: unknown): Promise<T> {
  return invoker()<T>(cmd, args);
}

export function getSavedServer(): Promise<SavedServer | null> {
  return invoke<SavedServer | null>("saved_server");
}

export function connect(args: ConnectArgs): Promise<void> {
  return invoke<void>("connect", args);
}

export function forgetSaved(): Promise<void> {
  return invoke<void>("forget_saved");
}
