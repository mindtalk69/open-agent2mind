import appIcon from "./assets/app-icon.svg";
import * as React from "react";
import { Alert, AlertDescription, AlertTitle } from "./components/ui/alert";
import { Button } from "./components/ui/button";
import { Card, CardContent } from "./components/ui/card";
import { Checkbox } from "./components/ui/checkbox";
import { Input } from "./components/ui/input";
import { Label } from "./components/ui/label";
import { FleetCanvas } from "./fleet/FleetCanvas";
import type { FleetMode } from "./fleet/fleetField.js";
import {
  connectArgs,
  loadSaved,
  localConnectArgs,
  savedConnectArgs,
  savedSubtitle,
  savedToForm,
} from "./launcher-flow";
import { connect, forgetSaved, getSavedServer, type ConnectArgs, type SavedServer } from "./tauri";

function savedTitle(saved: SavedServer): string {
  if (saved.tunnel) {
    const user = saved.tunnel.user.trim();
    const host = saved.tunnel.host.trim();
    return user ? `${user}@${host}` : host;
  }
  return saved.server;
}

type Place = "local" | "ssh";
type Attempt = "local" | "ssh" | "saved";

export default function App() {
  const [saved, setSaved] = React.useState<SavedServer | null | undefined>(undefined);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  const [attempt, setAttempt] = React.useState<Attempt | null>(null);

  // Choice step state. "This computer" is preselected.
  const [place, setPlace] = React.useState<Place>("local");
  const [step, setStep] = React.useState<"choose" | "ssh">("choose");
  // Showing the choice flow below the saved card ("Use another connection").
  const [useAnother, setUseAnother] = React.useState(false);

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
  const savedTokenRef = React.useRef<HTMLInputElement>(null);
  const savedConnectRef = React.useRef<HTMLButtonElement>(null);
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
  // again, so focus()/select() land on an enabled token input. The saved
  // retry has its own field; every other failure lands on the flow field.
  React.useEffect(() => {
    if (focusTokenAfterError.current && !busy && error) {
      focusTokenAfterError.current = false;
      const target = attempt === "saved" ? savedTokenRef.current : tokenRef.current;
      target?.focus();
      target?.select();
    }
  }, [busy, error, attempt]);

  // Load the saved connection once to fill the form: a slow keychain lookup
  // must not replace edits the user already typed. Nothing connects here;
  // the user starts the connection by clicking Connect or submitting the
  // form.
  React.useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        await loadSaved({
          getSavedServer,
          // Fills the SSH fields for a tunnel record.
          onLoaded: (next) => {
            if (cancelled || userInteracted.current) return;
            if (next && (next.tunnel || next.server)) {
              const form = savedToForm(next);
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
    // Runs once on mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // The saved view waits for the user: give the Connect button keyboard
  // focus so Enter connects.
  React.useEffect(() => {
    if (saved && !useAnother && !busy && !error) {
      savedConnectRef.current?.focus();
    }
  }, [saved, useAnother, busy, error]);

  const markInteracted = React.useCallback(() => {
    userInteracted.current = true;
  }, []);

  const resetFlow = React.useCallback(() => {
    setStep("choose");
    setAttempt(null);
    setError("");
    setToken("");
  }, []);

  // Choice Continue: SSH only opens the form; This computer connects at
  // once with the fixed loopback request. Either way this is the user's
  // click, so it marks interaction against a late saved_server lookup.
  const handleChoose = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      if (place === "ssh") {
        setStep("ssh");
        return;
      }
      setAttempt("local");
      void doConnect(localConnectArgs(""));
    },
    [doConnect, place],
  );

  const handleLocalRetry = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      void doConnect(localConnectArgs(token));
    },
    [doConnect, token],
  );

  const handleSshSubmit = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      setAttempt("ssh");
      void doConnect(
        connectArgs({
          mode: "ssh",
          server: "",
          host,
          user,
          keyPath,
          remotePort,
          sshPort,
          token,
          remember,
        }),
      );
    },
    [doConnect, host, user, keyPath, remotePort, sshPort, token, remember],
  );

  const handleSavedConnect = React.useCallback(() => {
    if (!saved) return;
    userInteracted.current = true;
    setAttempt("saved");
    void doConnect(savedConnectArgs(saved, ""));
  }, [doConnect, saved]);

  const handleSavedRetry = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      if (!saved) return;
      userInteracted.current = true;
      void doConnect(savedConnectArgs(saved, token));
    },
    [doConnect, saved, token],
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
    setUseAnother(false);
    setHost("");
    setUser("");
    setKeyPath("");
    setRemotePort("7317");
    setSshPort("22");
    setPlace("local");
    resetFlow();
  }, [resetFlow]);

  const fleetMode: FleetMode = error ? "error" : busy ? "connecting" : "idle";

  const showSavedCard = saved && !useAnother;
  const showFlow = !saved || useAnother;
  const showLocalRetry = showFlow && attempt === "local" && !!error;
  const showSsh = showFlow && step === "ssh" && !showLocalRetry;
  const showChoose = showFlow && !showSsh && !showLocalRetry;

  // Each failure with its own retry step already renders its alert there
  // (local retry, SSH form, saved retry). Any other error — a failed
  // Forget, a failed saved_server lookup — has no retry step, so the
  // fallback below shows it exactly once instead of swallowing it.
  const savedRetryShown = !!showSavedCard && attempt === "saved" && !!error && !busy;
  const sshErrorShown = showSsh && !!error;
  const showFallbackError = !!error && !busy && !showLocalRetry && !savedRetryShown && !sshErrorShown;

  const copy = (() => {
    if (busy) {
      return {
        title: "Connecting",
        lede:
          attempt === "local"
            ? "Reaching this computer and checking its access token."
            : attempt === "ssh"
              ? "Opening the SSH tunnel and checking your token."
              : "Reaching your saved connection and checking its token.",
      };
    }
    if (showLocalRetry) {
      return {
        title: "Couldn't connect to this computer",
        lede: "Fix the details below, or go back to choose another place.",
      };
    }
    if (showSsh) {
      return {
        title: "Connect to your server",
        lede: "Enter your SSH login and access token.",
      };
    }
    if (showSavedCard) {
      return {
        title: "Welcome back",
        lede: "Your last connection is saved. Connect, or use another connection.",
      };
    }
    return {
      title: "Where do your projects live?",
      lede: "You can add more places later. You don't need an account.",
    };
  })();

  return (
    <div className="launcher">
      <section className="launcher-route" aria-label="Fleet overview">
        <FleetCanvas mode={fleetMode} />
        <div className="launcher-brand">
          <img className="launcher-mark" src={appIcon} alt="" />
          <span className="launcher-name">
            <b>open-agent2mind</b>
            <small>Part of the agent2mind project</small>
          </span>
        </div>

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

        {showFallbackError && (
          <Alert>
            <AlertTitle>Something went wrong</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        {showSavedCard && (
          <Card>
            <CardContent className="grid min-w-0 grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1">
              <div className="min-w-0 break-all font-semibold">{savedTitle(saved)}</div>
              <div className="col-start-1 min-w-0 break-all font-[var(--font-mono)] text-[12.5px] text-[var(--muted-foreground)]">
                {savedSubtitle(saved)}
              </div>
              <div className="col-start-2 row-span-2 row-start-1 flex min-w-0 flex-wrap justify-end gap-1.5">
                <Button variant="ghost" size="sm" onClick={handleForget}>
                  Forget
                </Button>
                <Button
                  ref={savedConnectRef}
                  variant="primary"
                  size="sm"
                  onClick={handleSavedConnect}
                  disabled={busy}
                >
                  {busy ? "Connecting…" : "Connect"}
                </Button>
              </div>
            </CardContent>
          </Card>
        )}

        {showSavedCard && attempt === "saved" && error && !busy && (
          <form className="launcher-form" onSubmit={handleSavedRetry} noValidate>
            <fieldset disabled={busy} className="launcher-fieldset">
              <Alert>
                <AlertTitle>Couldn&apos;t connect</AlertTitle>
                <AlertDescription>{error}</AlertDescription>
              </Alert>
              <div className="launcher-field">
                <Label htmlFor="saved-token">Access token</Label>
                <Input
                  id="saved-token"
                  ref={savedTokenRef}
                  type="password"
                  autoComplete="current-password"
                  value={token}
                  onChange={(event) => {
                    markInteracted();
                    setToken(event.target.value);
                  }}
                />
              </div>
              <Button variant="primary" size="block" type="submit">
                Try again
              </Button>
            </fieldset>
          </form>
        )}

        {showSavedCard && !busy && (
          <Button
            variant="default"
            size="block"
            onClick={() => {
              // Opening the choice leaves the saved record behind: drop the
              // old error, attempt and typed token so they never leak into
              // the SSH form or keep the fleet red. The keychain copy the
              // card used stays untouched.
              markInteracted();
              setUseAnother(true);
              setAttempt(null);
              setError("");
              setToken("");
              focusTokenAfterError.current = false;
            }}
          >
            Use another connection
          </Button>
        )}

        {busy && (
          <div className="launcher-status" role="status">
            <span className="launcher-spinner" aria-hidden="true" />
            <span>
              Connecting to{" "}
              {attempt === "local"
                ? "this computer"
                : attempt === "ssh"
                  ? host.trim() || "your server"
                  : saved
                    ? savedTitle(saved)
                    : "your server"}
              …
            </span>
          </div>
        )}

        {showChoose && (
          <form className="launcher-form" onSubmit={handleChoose} noValidate>
            <fieldset disabled={busy} className="launcher-fieldset">
              <div
                className="launcher-choices"
                role="radiogroup"
                aria-label="Where do your projects live?"
              >
                <label className="launcher-choice">
                  <input
                    type="radio"
                    name="place"
                    value="local"
                    checked={place === "local"}
                    onChange={() => {
                      markInteracted();
                      setPlace("local");
                    }}
                  />
                  <span>
                    <b>This computer</b>
                    <small>Folders on this machine, including WSL.</small>
                  </span>
                </label>
                <label className="launcher-choice">
                  <input
                    type="radio"
                    name="place"
                    value="ssh"
                    checked={place === "ssh"}
                    onChange={() => {
                      markInteracted();
                      setPlace("ssh");
                    }}
                  />
                  <span>
                    <b>Server over SSH</b>
                    <small>Projects on another machine, using your SSH login.</small>
                  </span>
                </label>
              </div>
              <Button variant="primary" size="block" type="submit">
                {busy ? "Connecting…" : "Continue"}
              </Button>
              {useAnother && saved && (
                <Button
                  variant="ghost"
                  size="block"
                  type="button"
                  onClick={() => {
                    // Back to the Welcome back card without connecting:
                    // drop the choice-time error, attempt and typed token.
                    markInteracted();
                    setUseAnother(false);
                    setAttempt(null);
                    setError("");
                    setToken("");
                    focusTokenAfterError.current = false;
                  }}
                >
                  Back
                </Button>
              )}
            </fieldset>
          </form>
        )}

        {showLocalRetry && (
          <form className="launcher-form" onSubmit={handleLocalRetry} onInput={markInteracted} noValidate>
            <fieldset disabled={busy} className="launcher-fieldset">
              <Alert>
                <AlertTitle>Couldn&apos;t connect</AlertTitle>
                <AlertDescription>{error}</AlertDescription>
              </Alert>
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
              <Button variant="primary" size="block" type="submit">
                {busy ? "Connecting…" : "Try again"}
              </Button>
              <Button
                variant="ghost"
                size="block"
                type="button"
                onClick={() => {
                  markInteracted();
                  resetFlow();
                }}
              >
                Back
              </Button>
            </fieldset>
          </form>
        )}

        {showSsh && (
          <form className="launcher-form" onSubmit={handleSshSubmit} onInput={markInteracted} noValidate>
            <fieldset disabled={busy} className="launcher-fieldset">
              <div className="launcher-field">
                <Label htmlFor="host">Server</Label>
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
                <Label htmlFor="user">Username</Label>
                <Input
                  id="user"
                  data-mono
                  autoComplete="username"
                  spellCheck={false}
                  value={user}
                  onChange={(event) => setUser(event.target.value)}
                />
              </div>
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
              <details className="launcher-advanced">
                <summary>Advanced</summary>
                <div className="launcher-advanced-body">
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
              </details>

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
              <Button
                variant="ghost"
                size="block"
                type="button"
                onClick={() => {
                  markInteracted();
                  setStep("choose");
                  setError("");
                }}
              >
                Back
              </Button>
            </fieldset>
          </form>
        )}
      </section>
    </div>
  );
}
