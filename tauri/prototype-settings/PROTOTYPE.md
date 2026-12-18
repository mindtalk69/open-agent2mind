# PROTOTYPE: orchestrator settings page (throwaway)

Wayfinder ticket: `docs/wayfinder/open-agent2mind/24-settings-page-prototype.md`. Branch `prototype/settings-page`, never merged.
Scaffolded with `create-tauri-ui@1.2.2` (Vite + React + shadcn/ui, Tauri 2). Fake data only; shadcn theme mapped onto `src/tokens.css` (copy of `tauri/ui/tokens.css`) in `src/a2m-theme.css`.

Run (needs bun; browser is enough, no Tauri build):

    cd tauri/prototype-settings && bun install && bun run dev

Open http://localhost:5173/ and use the bottom bar (or ← →):
- `?variant=A` Profile cards · `B` Project table + explain · `C` Plain-language guide · `D` Polished (cult-ui: A + C, chosen)
- Four roles (ticket 26): `E` rows per project · `F` matrix + detail panel · `G` focus one role
- `?state=normal|failing|waiver|mismatch|first-run`
- `?mode=read|edit` (edit opens the waiver dialog when you pick a profile below the floor)

Floors are placeholders: Full = 58 (decided), Standard and Solo "to decide" (ticket 23).
