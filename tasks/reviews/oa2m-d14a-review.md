# D14a independent review — Providers, Assessments, Coordination polish

Scope: `git diff 1867dc3 ff7efc0`, including the short-window fix in `4ceefae`. Review only; no implementation or test files edited.

**Verdict: no blocking findings.** The reviewed diff stays within the brief and the focused tests, full app suite, formatting, and Clippy all pass.

## Blocking findings

None.

## Non-blocking suggestions

1. **Strengthen the short-window geometry regression test** (`app/tests/providers.rs:263`). The new test proves only that the table is at least 100 px high at a simulated 560x520 content-view size. The whole-final-row assertion in `lists_11_providers_and_selects_first_with_12_models_and_bound_agents` runs at the default size. At the minimum size, also scroll the outer detail and inner table and assert that the final model row is whole and Bound agents remains reachable; at a large size, assert that the table grows and the outer detail does not needlessly scroll. This would directly cover the nested-scroll behavior rather than only a height floor.
2. **Cover the online empty-value branch** (`app/tests/providers.rs:30`, `app/src/views/providers.rs:357`). The four offline placeholders are asserted, but the explicit requirement that online empty Endpoint, Credential, Fingerprint, and Last checked values remain `—` has no direct test. A non-offline state with empty fields would protect both sides of the branch.
3. **Add a geometry assertion for the Assessment state tag** (`app/src/views/assessments.rs:84`, `app/tests/assessments.rs:27`). The change correctly adds `text_sm()` and an `h_flex` wrapper, but current tests verify text and Revision alignment, not that the State tag no longer expands into a wide empty box. A bounds assertion relative to its text would guard the original visual defect.

## Checks performed

### Scope and acceptance criteria

- Read `tasks/agent-design-d14a-screens.md` and compared every requested item with `git diff 1867dc3 ff7efc0`.
- `git diff --name-only 1867dc3 ff7efc0` lists exactly the six allowlisted view/test files. No dependency, unrelated view, or production behavior changes outside the brief were found. `git diff --check 1867dc3 ff7efc0` passes.
- Providers: the title, exact subtitle, and offline line precede the tabs (`app/src/views/providers.rs:637`). Empty fields select `Not available offline` only while Offline and otherwise use the same em dash (`app/src/views/providers.rs:357`). The rejected-key Alert was already present in the base and remains read-only, as instructed.
- Assessments: the offline line is above the split, no page title was introduced, the redundant detail field grid is removed, the heading retains its state tag, Revision is right-aligned, and State tags use table-sized text (`app/src/views/assessments.rs:33`, `app/src/views/assessments.rs:84`, `app/src/views/assessments.rs:240`, `app/src/views/assessments.rs:412`, `app/src/views/assessments.rs:474`).
- Assessment stages carry only a comma-separated `String` in `AssessmentRow`; there is no per-stage status, outcome, or timestamp to display (`crates/a2m-model/src/lib.rs:187`). Keeping names only is therefore correct and does not invent data.
- Coordination: the offline line is at the top with no new heading; rows retain newest-first sorting and use `py_3`, a theme-token separator, a fixed muted time column, and a flexible summary (`app/src/views/coordination.rs:73`, `app/src/views/coordination.rs:97`, `app/src/views/coordination.rs:201`). `CoordinationEntry` has only `id`, `at`, and `summary`, so correctly no source tag is inferred from text (`app/src/state.rs:55`).

### Providers layout

- The detail owns an outer vertical scroll region, with content minimum height `rems(44.)`; below that height the whole pane scrolls rather than crushing the Models table (`app/src/views/providers.rs:433`).
- The Models section and table both use `flex_1().min_h_0()`, while the heading, filter, rejected alert, and Bound agents section do not shrink (`app/src/views/providers.rs:450`, `app/src/views/providers.rs:478`, `app/src/views/providers.rs:533`). At large sizes the table consumes remaining height instead of leaving the former fixed-height dead space.
- At short sizes there are two explicit scroll owners: the outer detail for reaching all sections and the inner DataTable for model rows. This is intentional rather than an unowned nested-scroll accident; the focused short-window test passes with a table height of at least 100 px. No concrete clipping or wasted-space defect was established from the reviewed code and headless geometry tests.

### Timestamp parser, accessibility, identity, and tokens

- `format_notice_time` uses `str::get` before slicing, rejects non-ASCII structure before indexed slices, validates month/day including leap years, rejects hour/minute/second overflow, and returns the original input on failure (`app/src/views/coordination.rs:13`). Non-UTC offsets and trailing junk are preserved rather than mislabeled UTC. The tests include malformed input, out-of-range fields, another month, fractional seconds, and full-width multi-byte digits; no slicing panic path was found.
- The full original ISO timestamp remains in each notice's accessibility label (`app/src/views/coordination.rs:97`). Provider detail, model filter/table, assessment detail/stages, and existing list rows retain accessible names. State is not conveyed by color alone.
- Repeated row/item IDs remain domain-derived (provider/model IDs, assessment IDs/stage names with duplicate occurrence, coordination entry IDs). No random or visible-position replacement was introduced, and no state mutation in `render` was found.
- New styling uses theme colors and rem/scale helpers. No raw hex, RGB, or direct `px(...)` was added to the three production views; the design token audit passes as part of `cargo test -p app`.

### Commands

- `cargo test -p app --test providers --test assessments --test coordination` — **pass**: 24 tests total (6 Providers, 12 Assessments including included view/state tests, 6 Coordination), 0 failed/ignored.
- `cargo test -p app` — **pass**: 137 tests, 0 failed/ignored.
- `cargo clippy --workspace --all-targets -- -D warnings` — **pass** on a complete standalone rerun. An earlier combined invocation timed out while Clippy was still compiling and was not counted as a result.
- `cargo fmt --check` — **pass**.
- `git diff --check 1867dc3 ff7efc0` — **pass**.
- Applied the installed `gpui-kit` and `gpui-kit-design-guides` review guidance, including scroll ownership, stable identity, accessibility, and design-review checklists.

## Unverified areas

- No native Windows GUI or screenshot review was performed. Actual 800x600 and maximized scrollbar appearance, platform wheel routing, text scaling, and visual row clipping remain unverified beyond the headless tests and layout inspection above.
- No long-localization or non-default rem/zoom manual pass was performed; these were not demonstrated by the requested test suites.
