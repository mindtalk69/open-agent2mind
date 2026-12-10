# oa2m-arch-s4b2-field-fix — test that an offline source freezes the field

Base: branch `agent/aider/oa2m-arch-s4b2-field` at `bcc7a16`. Lane: ui. Worker: aider. Timeout: 15m.

Files: app/tests/architecture_view.rs

## Why

Jev's gate escalated S4b-2 on tests (0.68): the new tests only count particles; nothing checks
that the field's energy follows the connection. The test state (`AppState::sample`) starts with
`ConnectionStatus::Offline`, which must freeze the field (`arch_fx::energy_for` returns 0 for
Disconnected, and `fx_connection(Offline)` is Disconnected).

## Change

Add ONE test at the end of `app/tests/architecture_view.rs`, in the style of
`the_field_is_seeded_from_the_map_size` (just above it in the file):

```rust
#[gpui_kit::test]
fn an_offline_source_freezes_the_field(cx: &mut TestAppContext) {
    let (_, state, view) = open_map(cx);
    // The sample state never connected: the field is there but still and muted.
    state.read_with(cx, |state, _| {
        assert_eq!(state.status(), ConnectionStatus::Offline)
    });
    view.update(cx, |view, cx| {
        let (particles, _, energy, frozen) = view.fx_field(cx);
        assert!(particles >= 12, "the field is seeded even when frozen");
        assert_eq!(energy, 0.0, "an offline source gives the field no energy");
        assert!(frozen, "zero energy freezes the field");
    });
}
```

`ConnectionStatus` is already imported in this file (the `connection_status_maps_to_fx_connection`
test uses it). Change nothing else.

## How to verify

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
```
