# Task: Launcher first screen with the live fleet background

<!-- plan: launcher-home r3 (authorized by the operator 2026-12-22). Required capability: ui.
     r1 and wait-for-connect are merged into main. Reviewer: separate review-lane session. -->

Files: tauri/ui/src/fleet/fleetField.js, tauri/ui/src/fleet/fleetField.d.ts, tauri/ui/src/fleet/FleetCanvas.tsx, tauri/ui/src/App.tsx, tauri/ui/src/index.css, tauri/ui/src/components/route.tsx, tauri/ui/tsconfig.json, tools/fleet-field.test.mjs

## Goal
Change the launcher's left side from the connection-route diagram to a product first screen: a live
fleet visual over a flowing background, with the headline "Run your coding agents as one team." The
connect panel and all current connection behaviour stay exactly as they are. The fleet visual is a
plain JavaScript ES module, so the build-free product website (`tasks/agent-product-site.md`) can
import the same file.

## Context
- Design reference (throwaway, not to be copied verbatim): `prototypes/09-launcher-home/index.html`
  and `prototypes/10-product/fleet-field.js`. Serve the repo root
  (`python -m http.server 8765 --bind 127.0.0.1`), open `/prototypes/09-launcher-home/` and use the
  switcher at the bottom to see idle, connecting, error and connected.
- Builds on the current launcher in `tauri/ui/src/` (Vite + React + shadcn). Read its `App.tsx` first.
- Design tokens: `tauri/ui/tokens.css`, unchanged and not moved. The visual reads its colours from
  the tokens at run time: `--orchestrator` (task sent), `--selection` (result returned), `--success`
  (change accepted), `--error`, `--edge-result` (spokes), `--glow-hermes`, `--glow-jev`, `--surface`,
  `--text-primary`, `--text-secondary`, `--font-sans`, `--font-mono`.
- Skills to load: `frontend-design:frontend-design`.
- Facts already decided (operator, 2026-12-20):
  - No step-by-step route on the first screen. The left side is a product first screen.
  - The fleet is calm: few, slow packets and soft glow. The flowing background must stay.
  - Agents on the ring: codex, agy, pi, opencode, codebuddy, kilocode, muse, goose, kimi, qwen, cline,
    copilot, aider, dsh, omp. Reviewers: codebuddy, kilocode. Hermes and JEV sit beside the
    orchestrator. It is an illustration, not live data.

## Scope
- In scope:
  - `tauri/ui/src/fleet/fleetField.js` (plain ES module, no imports) plus `fleetField.d.ts` for
    its types, framework-free, with
    `createFleetField(canvas, { anchor?, workers?, reviewers? }) => { setMode(mode), destroy() }`,
    where mode is `"idle" | "connecting" | "error" | "ok"`. It must match the prototype's behaviour:
    - A flowing background on its own layer that fades each frame instead of clearing, so particles
      leave streaks. Connecting and connected draw the flow in toward the orchestrator. Error turns
      the centre red and slows it.
    - A calm fleet on top: spokes, agent nodes with names, Hermes and JEV glows, and packets that go
      out to an agent and come back through a reviewer.
    - It redraws for the theme on `html[data-theme]` change, resizes with its container and caps the
      device pixel ratio at 2.
    - It pauses while the window is hidden. With `prefers-reduced-motion`, it draws one settled still
      frame and never animates.
    - `destroy()` stops the animation loop and removes every listener and observer.
  - A small React wrapper component that mounts the canvas and maps the launcher's connection state
    to `setMode`.
  - Left side of `App.tsx`: brand, the fleet canvas filling the panel, then the headline and the line
    "Connect to your agent2mind server to open the dashboard." at the bottom. Add a soft radial shade
    in `--map-bg` behind the text so it stays readable. Give the canvas `role="img"` and an
    `aria-label` that describes the scene.
  - Remove the route-diagram components and their styles.
- Out of scope — do NOT touch:
  - Connection logic, Tauri command calls, the connect panel, `tauri/src/**`, `crates/**`,
    `tauri/ui/tokens.css`, `tauri/ui/tokens.lock.json`, `tools/**`.
  - The product website (separate task).

## Acceptance criteria
- [ ] The left side shows the fleet over the flowing background, the headline and the line above;
      no route steps remain.
- [ ] Idle, connecting, error and connected each change the visual as in the prototype.
- [ ] With `prefers-reduced-motion: reduce`, the canvas is static: no `requestAnimationFrame` loop runs.
- [ ] Switching `data-theme` between dark and light recolours it with no leftover trails.
- [ ] Unmounting the wrapper calls `destroy()`; no loop, listener or observer survives (cover this
      with a unit test).
- [ ] On macOS, where the title bar overlays the page (`tauri.macos.conf.json`), the brand and
      canvas content stay clear of the window buttons. Keep the current macOS top inset
      (`window.__OA2M__.platform === "macos"`).
- [ ] No hex colours outside `tokens.css`.
- [ ] Connection behaviour is unchanged: the saved form fills in and waits for Connect (no auto-connect);
      Direct and SSH, Forget and error text work as before.

## How to verify
```bash
(cd tauri/ui && npm ci && npm run build && npx tsc --noEmit)
node tools/check-tokens.mjs
node --test tools/*.test.mjs
# if Playwright and Chromium are available on this host:
node tools/launcher-browser-check.mjs
```

## Constraints
- No new dependencies. Enable `allowJs` in `tsconfig.json` if needed. Canvas 2D only: no WebGL library and no animation library.
- Don't change Tauri command names, arguments or window URLs.
- Match existing code style; no unrelated refactors, renames or reformatting.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end
  of your output.

<!-- Orchestrator only: ui lane, Hermes picks; base=main -->
