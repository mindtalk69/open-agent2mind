# Task: open-agent2mind product website (static, Windows and Mac downloads)

<!-- plan: launcher-home r2 (draft, not authorized, not dispatched). Required capability: ui.
     Depends on: launcher-fleet (provides tauri/ui/src/fleet/fleetField.js) merged to main.
     Reviewer: separate review-lane session. -->

## Goal
A one-page product website in `site/` that presents open-agent2mind to visitors and gets them to
the Windows or Mac download. It shares the app's look: the same dashboard tokens and the same live
fleet visual as the launcher's first screen. No build step.

## Context
- Design reference (throwaway, not to be copied verbatim): `prototypes/10-product/index.html`.
  Serve the repo root (`python -m http.server 8765 --bind 127.0.0.1`) and open
  `/prototypes/10-product/`. It has a switch for light and dark at the bottom right.
- Fleet visual: import `createFleetField` from `../tauri/ui/src/fleet/fleetField.js` (made in the
  launcher-fleet task). Do not copy it.
- Tokens: link `../tauri/ui/tokens.css`. Do not copy or edit it.
- Skills to load: `frontend-design:frontend-design`.
- Facts the page may state, all from this repo (do not add others):
  - Runs on Windows 10 or later, and on Macs with an Intel chip.
  - The access token stays in the system keychain.
  - Connects directly or through SSH. Needs a running agent2mind server and its access token.
  - MIT license. Source: https://github.com/mindtalk69/open-agent2mind. Built on agent2mind:
    https://github.com/mindtalk69/agent2mind.
- Install and setup details (installer types, the unsigned-Mac first-open step, where the token
  is stored on each system) belong in the docs, not on this page (operator, 2026-12-20).
- Facts decided (operator, 2026-12-20): calm fleet with the flowing background; Windows and Mac
  shown side by side; no step-by-step explanation.

## Scope
- In scope:
  - `site/index.html` and `site/site.css`. The content and order follow the prototype:
    - header with GitHub and Download links;
    - hero with the headline "Run your coding agents as one team.", the description, "Download for
      Windows" and "Download for Mac", the platform line, and the fleet with its three-colour legend;
    - four features;
    - a "Get the app" section with one Windows card and one Mac card, each with only its system
      requirement and a download button, and a line saying the docs cover installing and connecting;
    - a footer.
  - Download links point to `https://github.com/mindtalk69/open-agent2mind/releases`.
  - A soft radial shade behind the hero text so it stays readable over the background.
- Out of scope — do NOT touch:
  - Hosting or deployment (GitHub Pages, domain): a separate decision.
  - Apple silicon or Linux downloads: no such build exists. Do not mention them.
  - `tauri/**`, `crates/**`, `tools/**`, `.github/**`.
  - Any "View source" button in the hero: the Mac button takes that place.

## Acceptance criteria
- [ ] The page has no horizontal scroll at 375, 768, 1280 and 1440 wide.
- [ ] The fleet canvas has `role="img"` and a descriptive `aria-label`. Every control can be reached
      with Tab and shows a visible focus ring.
- [ ] With `prefers-reduced-motion: reduce`, the canvas shows a still frame.
- [ ] Light and dark (`html[data-theme]`) are both readable.
- [ ] No hex colours outside `tokens.css`. No external fonts, scripts or CDNs.
- [ ] Every fact on the page is in the list above, and no install or setup steps appear on it.

## How to verify
```bash
python -m http.server 8765 --bind 127.0.0.1   # from the repo root, then open /site/
# In the browser: check the widths above, toggle data-theme, and emulate reduced motion.
node tools/check-tokens.mjs
```

## Constraints
- No new dependencies and no build tooling.
- Match the prototype's copy unless a fact above makes it wrong.
- If something is ambiguous, choose the simplest option and explain it in a short note at the end
  of your output.

<!-- Orchestrator only: agent=<ui lane, Hermes picks> branch=agent/<agent>/product-site base=main (after launcher-fleet merge) -->
