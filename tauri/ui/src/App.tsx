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
  isTokenRejected,
  loadSaved,
  localConnectArgs,
  normalizePrivateServer,
  PRIVATE_ADDRESS_HINT,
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

type Place = "local" | "ssh" | "private";
type Attempt = "local" | "ssh" | "saved" | "private";

export default function App() {
  const [saved, setSaved] = React.useState<SavedServer | null | undefined>(undefined);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  const [attempt, setAttempt] = React.useState<Attempt | null>(null);

  // Choice step state. "This computer" is preselected.
  const [place, setPlace] = React.useState<Place>("local");
  const [step, setStep] = React.useState<"choose" | "ssh" | "private">("choose");
  // Showing the choice flow below the saved card ("Use another connection").
  const [useAnother, setUseAnother] = React.useState(false);

  const [host, setHost] = React.useState("");
  const [user, setUser] = React.useState("");
  const [keyPath, setKeyPath] = React.useState("");
  const [remotePort, setRemotePort] = React.useState("7317");
  const [sshPort, setSshPort] = React.useState("22");
  const [token, setToken] = React.useState("");
  const tokenPlace = React.useRef<Place>("local");
  const [remember, setRemember] = React.useState(true);

  // Private-network form state. The encryption checkbox starts unticked and
  // unticks itself whenever the address changes, so Connect stays gated on
  // an explicit confirmation for the address shown.
  const [privateAddress, setPrivateAddress] = React.useState("");
  const [privateConfirmed, setPrivateConfirmed] = React.useState(false);
  const [privateAddressError, setPrivateAddressError] = React.useState("");

  // SSH field errors: empty Server/Username block the request, name the
  // field beside it, and focus it.
  const [sshHostError, setSshHostError] = React.useState("");
  const [sshUserError, setSshUserError] = React.useState("");

  const userInteracted = React.useRef(false);
  const busyRef = React.useRef(false);
  const tokenRef = React.useRef<HTMLInputElement>(null);
  const hostRef = React.useRef<HTMLInputElement>(null);
  const userRef = React.useRef<HTMLInputElement>(null);
  const privateAddressRef = React.useRef<HTMLInputElement>(null);
  const retryRef = React.useRef<HTMLButtonElement>(null);
  const savedTokenRef = React.useRef<HTMLInputElement>(null);
  const savedConnectRef = React.useRef<HTMLButtonElement>(null);
  const focusTokenAfterError = React.useRef(false);
  const focusRetryAfterError = React.useRef(false);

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
      // the focus target is focused from the effect below once the non-busy
      // render commits instead of here. The token field only helps when the
      // token was rejected; any other error focuses Try again instead.
      const message = typeof err === "string" ? err : String(err);
      const rejected = isTokenRejected(message);
      setError(message);
      busyRef.current = false;
      setBusy(false);
      focusTokenAfterError.current = rejected;
      focusRetryAfterError.current = !rejected;
    }
  }, []);

  // Runs after the non-busy render commits, when the fieldset is enabled
  // again, so focus()/select() land on enabled controls. The saved retry
  // has its own token field; every other token failure lands on the flow
  // field. Non-token failures land on Try again.
  React.useEffect(() => {
    if (busy || !error) return;
    if (focusTokenAfterError.current) {
      focusTokenAfterError.current = false;
      focusRetryAfterError.current = false;
      const target = attempt === "saved" ? savedTokenRef.current : tokenRef.current;
      target?.focus();
      target?.select();
      return;
    }
    if (focusRetryAfterError.current) {
      focusRetryAfterError.current = false;
      retryRef.current?.focus();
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

  const clearErrorFocusFlags = React.useCallback(() => {
    focusTokenAfterError.current = false;
    focusRetryAfterError.current = false;
  }, []);

  const resetFlow = React.useCallback(() => {
    setStep("choose");
    setAttempt(null);
    setError("");
    setToken("");
  }, []);

  // Choice Continue: SSH and the private network only open their form; This
  // computer connects at once with the fixed loopback request. Either way
  // this is the user's click, so it marks interaction against a late
  // saved_server lookup.
  const handleChoose = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      // Back preserves the token; opening a different place must not reuse it.
      if (tokenPlace.current !== place) setToken("");
      tokenPlace.current = place;
      if (place === "ssh") {
        setStep("ssh");
        return;
      }
      if (place === "private") {
        setStep("private");
        return;
      }
      setAttempt("local");
      void doConnect(localConnectArgs(""));
    },
    [doConnect, place],
  );

  // Whether the current error is a refused token. Only then does a token
  // field (and a token-bearing retry) make sense; any other error retries
  // with an empty token.
  const tokenRejected = isTokenRejected(error);

  const handleLocalRetry = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      void doConnect(localConnectArgs(tokenRejected ? token : ""));
    },
    [doConnect, token, tokenRejected],
  );

  const handlePrivateSubmit = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      const normalized = normalizePrivateServer(privateAddress);
      if (!normalized) {
        setPrivateAddressError(PRIVATE_ADDRESS_HINT);
        privateAddressRef.current?.focus();
        return;
      }
      setPrivateAddressError("");
      setAttempt("private");
      void doConnect({
        server: normalized,
        token,
        remember,
        tunnel: null,
      });
    },
    [doConnect, privateAddress, token, remember],
  );

  const handleSshSubmit = React.useCallback(
    (event: React.FormEvent) => {
      event.preventDefault();
      userInteracted.current = true;
      const hostError = host.trim() ? "" : "Enter the server name";
      const userError = user.trim() ? "" : "Enter your username";
      setSshHostError(hostError);
      setSshUserError(userError);
      if (hostError || userError) {
        (hostError ? hostRef : userRef).current?.focus();
        return;
      }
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
      void doConnect(savedConnectArgs(saved, tokenRejected ? token : ""));
    },
    [doConnect, saved, token, tokenRejected],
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
    setPrivateAddress("");
    setPrivateConfirmed(false);
    setPrivateAddressError("");
    setSshHostError("");
    setSshUserError("");
    setPlace("local");
    resetFlow();
  }, [resetFlow]);

  const fleetMode: FleetMode = error ? "error" : busy ? "connecting" : "idle";

  const showSavedCard = saved && !useAnother;
  const showFlow = !saved || useAnother;
  const showLocalRetry = showFlow && attempt === "local" && !!error;
  const showSsh = showFlow && step === "ssh" && !showLocalRetry;
  const showPrivate = showFlow && step === "private" && !showLocalRetry;
  const showChoose = showFlow && !showSsh && !showPrivate && !showLocalRetry;

  // Each failure with its own retry step already renders its alert there
  // (local retry, private form, SSH form, saved retry). Any other error — a
  // failed Forget, a failed saved_server lookup — has no retry step, so the
  // fallback below shows it exactly once instead of swallowing it.
  const savedRetryShown = !!showSavedCard && attempt === "saved" && !!error && !busy;
  const sshErrorShown = showSsh && !!error;
  const privateErrorShown = showPrivate && !!error;
  const showFallbackError =
    !!error && !busy && !showLocalRetry && !savedRetryShown && !sshErrorShown && !privateErrorShown;

  const copy = (() => {
    if (busy) {
      return {
        title: "Connecting",
        lede:
          attempt === "local"
            ? "Reaching this computer and checking its access token."
            : attempt === "private"
              ? "Reaching your server over your private network."
              : attempt === "ssh"
                ? "Opening the SSH tunnel and checking your token."
                : "Reaching your saved connection and checking its token.",
      };
    }
    if (showLocalRetry) {
      if (tokenRejected) {
        return {
          title: "This computer needs an access token",
          lede: "Enter the access token for this computer.",
        };
      }
      return {
        title: "agent2mind isn't running on this computer",
        lede: "Start it here, or connect to a server where it already runs.",
      };
    }
    if (showPrivate) {
      return {
        title: "Connect over your private network",
        lede: "Your private network must be connected on both machines. On ordinary Wi-Fi or the internet, use SSH instead.",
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
              {tokenRejected && (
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
              )}
              <Button ref={retryRef} variant="primary" size="block" type="submit">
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
              clearErrorFocusFlags();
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
                : attempt === "private"
                  ? privateAddress.trim() || "your server"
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
                <label className="launcher-choice">
                  <input
                    type="radio"
                    name="place"
                    value="private"
                    checked={place === "private"}
                    onChange={() => {
                      markInteracted();
                      setPlace("private");
                    }}
                  />
                  <span>
                    <b>Server on my private network</b>
                    <small>Tailscale, WireGuard or a company VPN.</small>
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
                    clearErrorFocusFlags();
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
              {tokenRejected && (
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
              )}
              <Button ref={retryRef} variant="primary" size="block" type="submit">
                {busy ? "Connecting…" : "Try again"}
              </Button>
              <Button
                variant="ghost"
                size="block"
                type="button"
                onClick={() => {
                  markInteracted();
                  resetFlow();
                  clearErrorFocusFlags();
                }}
              >
                {tokenRejected ? "Back" : "Choose another place"}
              </Button>
            </fieldset>
          </form>
        )}

        {showPrivate && (
          <form className="launcher-form" onSubmit={handlePrivateSubmit} onInput={markInteracted} noValidate>
            <fieldset disabled={busy} className="launcher-fieldset">
              <div className="launcher-field">
                <Label htmlFor="private-address">Server address</Label>
                <Input
                  id="private-address"
                  ref={privateAddressRef}
                  data-mono
                  placeholder="100.64.0.10:7317"
                  autoComplete="off"
                  spellCheck={false}
                  value={privateAddress}
                  onChange={(event) => {
                    // A new address needs a fresh confirmation: whatever was
                    // true for the old address says nothing about this one.
                    markInteracted();
                    setPrivateAddress(event.target.value);
                    setPrivateConfirmed(false);
                    if (privateAddressError) setPrivateAddressError("");
                  }}
                />
                {privateAddressError && (
                  <span className="launcher-error" role="alert">
                    {privateAddressError}
                  </span>
                )}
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

              <label className="launcher-check" htmlFor="private-ok">
                <Checkbox
                  id="private-ok"
                  checked={privateConfirmed}
                  onCheckedChange={(checked) => {
                    markInteracted();
                    setPrivateConfirmed(checked === true);
                  }}
                />
                This address is on Tailscale or another encrypted private network
              </label>

              <label className="launcher-check" htmlFor="remember-private">
                <Checkbox
                  id="remember-private"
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
                  <AlertDescription>
                    <div>{error}</div>
                    {!tokenRejected && (
                      <div>Check that Tailscale or your VPN is connected on this computer.</div>
                    )}
                  </AlertDescription>
                </Alert>
              )}

              <Button
                ref={retryRef}
                variant="primary"
                size="block"
                type="submit"
                disabled={busy || !privateConfirmed || !privateAddress.trim()}
              >
                {busy ? "Connecting…" : error ? "Try again" : "Connect"}
              </Button>
              <Button
                variant="ghost"
                size="block"
                type="button"
                onClick={() => {
                  // Back keeps what was typed: the address, the token and
                  // the confirmation survive the round trip to the choice.
                  markInteracted();
                  setStep("choose");
                  setError("");
                  setPrivateAddressError("");
                  clearErrorFocusFlags();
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
                  ref={hostRef}
                  data-mono
                  placeholder="for example mlk-server"
                  autoComplete="off"
                  spellCheck={false}
                  value={host}
                  onChange={(event) => {
                    setHost(event.target.value);
                    if (sshHostError) setSshHostError("");
                  }}
                />
                {sshHostError && (
                  <span className="launcher-error" role="alert">
                    {sshHostError}
                  </span>
                )}
              </div>
              <div className="launcher-field">
                <Label htmlFor="user">Username</Label>
                <Input
                  id="user"
                  ref={userRef}
                  data-mono
                  autoComplete="username"
                  spellCheck={false}
                  value={user}
                  onChange={(event) => {
                    setUser(event.target.value);
                    if (sshUserError) setSshUserError("");
                  }}
                />
                {sshUserError && (
                  <span className="launcher-error" role="alert">
                    {sshUserError}
                  </span>
                )}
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

              <Button ref={retryRef} variant="primary" size="block" type="submit">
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
                  clearErrorFocusFlags();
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
