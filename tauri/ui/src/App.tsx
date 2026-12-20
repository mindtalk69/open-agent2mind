import * as React from "react";
import { Alert, AlertDescription, AlertTitle } from "./components/ui/alert";
import { Button } from "./components/ui/button";
import { Card, CardContent } from "./components/ui/card";
import { Checkbox } from "./components/ui/checkbox";
import { Input } from "./components/ui/input";
import { Label } from "./components/ui/label";
import { Tabs, TabsList, TabsTrigger } from "./components/ui/tabs";
import { RouteDiagram, type RouteState } from "./components/route";
import { connect, forgetSaved, getSavedServer, type SavedServer } from "./tauri";

function isManual(): boolean {
  return new URLSearchParams(window.location.search).getAll("manual").includes("1");
}

function savedTitle(saved: SavedServer): string {
  if (saved.tunnel) {
    const user = saved.tunnel.user.trim();
    const host = saved.tunnel.host.trim();
    return user ? `${user}@${host}` : host;
  }
  return saved.server;
}

function savedSubtitle(saved: SavedServer): string {
  if (saved.tunnel) {
    return `via SSH, port ${saved.tunnel.remote_port}`;
  }
  return "direct connection";
}

export default function App() {
  const [saved, setSaved] = React.useState<SavedServer | null | undefined>(undefined);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");

  const [mode, setMode] = React.useState<"direct" | "ssh">("direct");
  const [server, setServer] = React.useState("");
  const [host, setHost] = React.useState("");
  const [user, setUser] = React.useState("");
  const [keyPath, setKeyPath] = React.useState("");
  const [remotePort, setRemotePort] = React.useState("7317");
  const [sshPort, setSshPort] = React.useState("22");
  const [token, setToken] = React.useState("");
  const [remember, setRemember] = React.useState(true);

  const userInteracted = React.useRef(false);
  const busyRef = React.useRef(false);
  const tokenRef = React.useRef<HTMLInputElement>(null);

  // macOS overlay titlebar leaves no drag space without this, as before.
  React.useEffect(() => {
    if (window.__OA2M__?.platform === "macos") {
      document.body.style.paddingTop = "40px";
      return () => {
        document.body.style.paddingTop = "";
      };
    }
    return undefined;
  }, []);

  const doConnect = React.useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    setError("");
    const ssh = mode === "ssh";
    try {
      await connect({
        // Same argument shape the previous page sent: an empty server means
        // "tunnel mode", and an empty token means "use the saved one".
        server: ssh ? "" : server,
        token,
        remember,
        tunnel: ssh
          ? {
              host,
              user,
              key_path: keyPath || null,
              remote_port: Number(remotePort),
              ssh_port: Number(sshPort),
            }
          : null,
      });
      // On success the window navigates to the dashboard and this page
      // unloads, so the button stays in its connecting state.
    } catch (err) {
      // Show the Rust message verbatim; never guess which hop failed.
      setError(typeof err === "string" ? err : String(err));
      busyRef.current = false;
      setBusy(false);
      tokenRef.current?.focus();
      tokenRef.current?.select();
    }
  }, [mode, server, host, user, keyPath, remotePort, sshPort, token, remember]);

  // Load the saved connection once, mirroring the previous page exactly:
  // a slow keychain lookup must not replace edits or start a second
  // connection, and user input stops a late auto-connect.
  React.useEffect(() => {
    let cancelled = false;
    (async () => {
      let next: SavedServer | null = null;
      try {
        next = await getSavedServer();
      } catch (err) {
        if (!cancelled && !userInteracted.current) {
          setError(typeof err === "string" ? err : String(err));
        }
        return;
      }
      if (cancelled || userInteracted.current) return;
      if (next && (next.tunnel || next.server)) {
        if (next.tunnel) {
          setMode("ssh");
          setHost(next.tunnel.host);
          setUser(next.tunnel.user);
          setKeyPath(next.tunnel.key_path ?? "");
          setRemotePort(String(next.tunnel.remote_port));
          setSshPort(String(next.tunnel.ssh_port));
        } else {
          setMode("direct");
          setServer(next.server);
        }
        setSaved(next);
        // Auto-connect only when launched without ?manual=1. The token
        // stays in the OS keychain: an empty token tells Rust to use it.
        if (!isManual()) {
          await doConnect();
        }
      } else {
        setSaved(null);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [doConnect]);

  const markInteracted = React.useCallback(() => {
    userInteracted.current = true;
  }, []);

  const handleSubmit = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      void doConnect();
    },
    [doConnect],
  );

  const handleStop = React.useCallback(() => {
    // Back to the saved view without auto-connecting again.
    window.location.assign("index.html?manual=1");
  }, []);

  const handleForget = React.useCallback(async () => {
    userInteracted.current = true;
    setError("");
    try {
      await forgetSaved();
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
      return;
    }
    setSaved(null);
    setMode("direct");
    setServer("");
    setHost("");
    setUser("");
    setKeyPath("");
    setRemotePort("7317");
    setSshPort("22");
  }, []);

  const routeState: RouteState = error ? "error" : busy ? "connecting" : "idle";

  const copy = (() => {
    if (busy) {
      return {
        title: "Connecting",
        lede:
          mode === "ssh"
            ? "Opening the SSH tunnel and checking your token."
            : "Reaching your server and checking your token.",
      };
    }
    if (error) {
      return {
        title: "Connection failed",
        lede: "The message below comes straight from the server. Fix the details and try again.",
      };
    }
    if (saved) {
      return {
        title: "Welcome back",
        lede: "Your last connection is saved. Connect, or forget it to set up a new one.",
      };
    }
    return {
      title: "Connect to your server",
      lede: "Enter the address of the machine running agent2mind and its access token.",
    };
  })();

  return (
    <div className="launcher">
      <section className="launcher-route" aria-label="Connection route">
        <div className="launcher-brand">
          <span className="launcher-mark" aria-hidden="true">
            <svg
              viewBox="0 0 24 24"
              fill="none"
              stroke="var(--selection)"
              strokeWidth="2"
              strokeLinecap="round"
            >
              <circle cx="6" cy="6" r="2.5" />
              <circle cx="18" cy="12" r="2.5" />
              <circle cx="6" cy="18" r="2.5" />
              <path d="M8.3 7.1 15.7 10.9M8.3 16.9l7.4-3.8" />
            </svg>
          </span>
          <b>open-agent2mind</b>
        </div>

        <RouteDiagram
          labels={{ mode, server, host, user, sshPort, remotePort }}
          state={routeState}
          live={busy}
        />

        <div className="launcher-pitch">
          <h2>Run your coding agents as one team.</h2>
          <p>Connect to your agent2mind server to open the dashboard.</p>
        </div>
      </section>

      <section className="launcher-panel">
        <div>
          <h1>{copy.title}</h1>
          <p className="launcher-lede">{copy.lede}</p>
        </div>

        {saved && !busy && (
          <Card>
            <CardContent className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1">
              <div className="font-semibold">{savedTitle(saved)}</div>
              <div className="col-start-1 font-[var(--font-mono)] text-[12.5px] text-[var(--muted-foreground)]">
                {savedSubtitle(saved)}
              </div>
              <div className="col-start-2 row-span-2 row-start-1 flex gap-1.5">
                <Button variant="ghost" size="sm" onClick={handleForget}>
                  Forget
                </Button>
                <Button variant="primary" size="sm" onClick={() => void doConnect()}>
                  Connect
                </Button>
              </div>
            </CardContent>
          </Card>
        )}

        {busy && (
          <div>
            <div className="launcher-status">
              <span className="launcher-spinner" aria-hidden="true" />
              <span>
                Connecting to{" "}
                {mode === "ssh" ? host.trim() || "your server" : server.trim() || "your server"}…
              </span>
            </div>
            <Button variant="ghost" size="sm" onClick={handleStop} className="mt-3">
              Stop and edit connection
            </Button>
          </div>
        )}

        {!busy && (
          <form className="launcher-form" onSubmit={handleSubmit} onInput={markInteracted} noValidate>
            <Tabs
              value={mode}
              onValueChange={(value) => {
                markInteracted();
                setMode(value === "ssh" ? "ssh" : "direct");
              }}
            >
              <TabsList aria-label="Connection method">
                <TabsTrigger value="direct">Direct</TabsTrigger>
                <TabsTrigger value="ssh">Through SSH</TabsTrigger>
              </TabsList>
            </Tabs>

            {mode === "direct" ? (
              <div className="launcher-field">
                <Label htmlFor="server">Server address</Label>
                <Input
                  id="server"
                  data-mono
                  placeholder="http://mlk-server:7317"
                  autoComplete="url"
                  spellCheck={false}
                  value={server}
                  onChange={(event) => setServer(event.target.value)}
                />
              </div>
            ) : (
              <div className="grid gap-3.5">
                <div className="launcher-row">
                  <div className="launcher-field">
                    <Label htmlFor="host">Host</Label>
                    <Input
                      id="host"
                      data-mono
                      placeholder="mlk-server"
                      autoComplete="off"
                      spellCheck={false}
                      value={host}
                      onChange={(event) => setHost(event.target.value)}
                    />
                  </div>
                  <div className="launcher-field">
                    <Label htmlFor="user">User</Label>
                    <Input
                      id="user"
                      data-mono
                      autoComplete="username"
                      spellCheck={false}
                      value={user}
                      onChange={(event) => setUser(event.target.value)}
                    />
                  </div>
                </div>
                <div className="launcher-field">
                  <Label htmlFor="key">
                    Key file <span className="launcher-hint">optional</span>
                  </Label>
                  <Input
                    id="key"
                    data-mono
                    placeholder="~/.ssh/id_ed25519"
                    autoComplete="off"
                    spellCheck={false}
                    value={keyPath}
                    onChange={(event) => setKeyPath(event.target.value)}
                  />
                </div>
                <div className="launcher-row">
                  <div className="launcher-field">
                    <Label htmlFor="rport">Server port</Label>
                    <Input
                      id="rport"
                      data-mono
                      inputMode="numeric"
                      autoComplete="off"
                      spellCheck={false}
                      value={remotePort}
                      onChange={(event) => setRemotePort(event.target.value)}
                    />
                  </div>
                  <div className="launcher-field">
                    <Label htmlFor="sport">SSH port</Label>
                    <Input
                      id="sport"
                      data-mono
                      inputMode="numeric"
                      autoComplete="off"
                      spellCheck={false}
                      value={sshPort}
                      onChange={(event) => setSshPort(event.target.value)}
                    />
                  </div>
                </div>
              </div>
            )}

            <div className="launcher-field">
              <Label htmlFor="token">Access token</Label>
              <Input
                id="token"
                ref={tokenRef}
                type="password"
                autoComplete="current-password"
                value={token}
                onChange={(event) => setToken(event.target.value)}
              />
            </div>

            <label className="launcher-check" htmlFor="remember">
              <Checkbox
                id="remember"
                checked={remember}
                onCheckedChange={(checked) => {
                  markInteracted();
                  setRemember(checked === true);
                }}
              />
              Remember on this computer
            </label>

            {error && (
              <Alert>
                <AlertTitle>Couldn&apos;t connect</AlertTitle>
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}

            <Button variant="primary" size="block" type="submit">
              {error ? "Try again" : "Connect"}
            </Button>
          </form>
        )}
      </section>
    </div>
  );
}
