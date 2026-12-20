import * as React from "react";
import { Alert, AlertDescription, AlertTitle } from "./components/ui/alert";
import { Button } from "./components/ui/button";
import { Card, CardContent } from "./components/ui/card";
import { Checkbox } from "./components/ui/checkbox";
import { Input } from "./components/ui/input";
import { Label } from "./components/ui/label";
import { Tabs, TabsList, TabsTrigger } from "./components/ui/tabs";
import { RouteDiagram, type RouteState } from "./components/route";
import { autoConnect, connectArgs, savedToForm, type LauncherForm } from "./launcher-flow";
import { connect, forgetSaved, getSavedServer, type ConnectArgs, type SavedServer } from "./tauri";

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
  const focusTokenAfterError = React.useRef(false);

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

  // Takes the request as an argument and reads no form state, so this
  // callback is stable and the load effect below runs exactly once.
  const doConnect = React.useCallback(async (args: ConnectArgs) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    setError("");
    try {
      await connect(args);
      // On success the window navigates to the dashboard and this page
      // unloads, so the button stays in its connecting state.
    } catch (err) {
      // Show the Rust message verbatim; never guess which hop failed.
      // setBusy(false) does not re-enable the fieldset synchronously, so
      // the token field is focused from the effect below once the non-busy
      // render commits instead of here.
      setError(typeof err === "string" ? err : String(err));
      busyRef.current = false;
      setBusy(false);
      focusTokenAfterError.current = true;
    }
  }, []);

  // Runs after the non-busy render commits, when the fieldset is enabled
  // again, so focus()/select() land on an enabled token input.
  React.useEffect(() => {
    if (focusTokenAfterError.current && !busy && error) {
      focusTokenAfterError.current = false;
      tokenRef.current?.focus();
      tokenRef.current?.select();
    }
  }, [busy, error]);

  // Load the saved connection once, mirroring the previous page exactly:
  // a slow keychain lookup must not replace edits or start a second
  // connection, and user input stops a late auto-connect. The request for
  // the initial connection is built from the saved record itself, never
  // from state.
  React.useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        await autoConnect({
          getSavedServer,
          connect: (args) => doConnect(args),
          isManual,
          interacted: () => cancelled || userInteracted.current,
          // Fills the form synchronously before the initial connect starts,
          // so a pending saved connection already shows its tab and fields.
          onLoaded: (next) => {
            if (cancelled || userInteracted.current) return;
            if (next && (next.tunnel || next.server)) {
              const form = savedToForm(next);
              setMode(form.mode);
              setServer(form.server);
              setHost(form.host);
              setUser(form.user);
              setKeyPath(form.keyPath);
              setRemotePort(form.remotePort);
              setSshPort(form.sshPort);
              setToken(form.token);
              setRemember(form.remember);
              setSaved(next);
            } else {
              setSaved(null);
            }
          },
        });
      } catch (err) {
        if (!cancelled && !userInteracted.current) {
          setError(typeof err === "string" ? err : String(err));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
    // Runs once on mount. doConnect reads no state, so it never changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const markInteracted = React.useCallback(() => {
    userInteracted.current = true;
  }, []);

  const liveForm = (): LauncherForm => ({
    mode,
    server,
    host,
    user,
    keyPath,
    remotePort,
    sshPort,
    token,
    remember,
  });

  const handleSubmit = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      void doConnect(connectArgs(liveForm()));
    },
    // liveForm reads the current fields; doConnect is stable.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [doConnect, mode, server, host, user, keyPath, remotePort, sshPort, token, remember],
  );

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
                <Button variant="primary" size="sm" onClick={() => void doConnect(connectArgs(liveForm()))}>
                  Connect
                </Button>
              </div>
            </CardContent>
          </Card>
        )}

        {busy && (
          <div className="launcher-status" role="status">
            <span className="launcher-spinner" aria-hidden="true" />
            <span>
              Connecting to{" "}
              {mode === "ssh" ? host.trim() || "your server" : server.trim() || "your server"}…
            </span>
          </div>
        )}

        <form className="launcher-form" onSubmit={handleSubmit} onInput={markInteracted} noValidate>
          <fieldset disabled={busy} className="launcher-fieldset">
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
              {busy ? "Connecting…" : error ? "Try again" : "Connect"}
            </Button>
          </fieldset>
        </form>
      </section>
    </div>
  );
}
