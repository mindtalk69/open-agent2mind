//! Rust port of agent2mind `test/arch-fx.test.mjs` (slice S4a) plus controller cases from the plan.
//!
//! Skipped JS cases (DOM, style.css/index.html/app.js greps and the `gained` class helper —
//! paint-layer concerns, not part of the GPUI-free model):
//! - `every ripple color is a theme token` (the state→tone mapping is covered; the css token
//!   definitions live in the theme, checked by the theme tests)
//! - `class transitions are detected only on entry`
//! - `the effects layer is loaded and never writes map text or state`
//! - the two execCollab / status-pill regression greps

#[path = "../src/arch_fx.rs"]
mod arch_fx;

use arch_fx::*;
use std::collections::BTreeMap;

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-5,
        "expected {expected}, got {actual}"
    );
}

fn agent(state: &str, cx: f32, cy: f32, w: f32, h: f32) -> FxAgent {
    FxAgent {
        state: state.to_owned(),
        center: (cx, cy),
        size: (w, h),
    }
}

fn agents(entries: &[(&str, &str, f32, f32, f32, f32)]) -> BTreeMap<String, FxAgent> {
    entries
        .iter()
        .map(|(id, state, cx, cy, w, h)| ((*id).to_owned(), agent(state, *cx, *cy, *w, *h)))
        .collect()
}

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn snap(
    scope: &str,
    agents: BTreeMap<String, FxAgent>,
    values: BTreeMap<String, String>,
) -> FxSnapshot {
    FxSnapshot {
        scope: scope.to_owned(),
        agents,
        values,
    }
}

#[test]
fn timing_constants_match_the_js_source() {
    assert_eq!(FLASH_MS, 900.0);
    assert_eq!(FLASH_GAP_MS, 400.0);
    assert_eq!(SHIFT_MS, 950.0);
    assert_eq!(MAX_RIPPLES, 14);
    assert!((FRAME_MS - 1000.0 / 30.0).abs() < 1e-9);
    assert_eq!(LINK_REACH, 118.0);
}

#[test]
fn state_shift_needs_two_painted_states_that_differ() {
    assert!(is_state_shift(Some("running"), Some("completed")));
    assert!(
        is_state_shift(Some(""), Some("running")),
        "idle (no task) to running is news"
    );
    assert!(!is_state_shift(Some("running"), Some("running")));
    assert!(
        !is_state_shift(None, Some("running")),
        "a panel that was not painted before is not news"
    );
    assert!(!is_state_shift(Some("running"), None));
    assert!(!is_state_shift(Some(""), Some("")));
}

#[test]
fn tone_for_state_covers_every_mapped_state_and_stays_silent_on_unknown() {
    let cases = [
        ("running", FxTone::Running),
        ("dispatching", FxTone::Running),
        ("verifying_assignment", FxTone::Queued),
        ("queued", FxTone::Queued),
        ("assigned", FxTone::Queued),
        ("cancelling", FxTone::Waiting),
        ("waiting", FxTone::Waiting),
        ("blocked", FxTone::Waiting),
        ("awaiting_review", FxTone::Waiting),
        ("awaiting_orchestrator", FxTone::Waiting),
        ("awaiting_human", FxTone::Waiting),
        ("completed", FxTone::Completed),
        ("failed", FxTone::Failed),
        ("cancelled", FxTone::Idle),
    ];
    for (state, tone) in cases {
        assert_eq!(tone_for_state(state), Some(tone), "state={state}");
    }
    for state in ["", "unknown", "Running", "running "] {
        assert_eq!(tone_for_state(state), None, "state={state:?}");
    }
}

#[test]
fn highlights_are_rate_limited_per_key() {
    assert!(should_flash(None, 1000.0, FLASH_GAP_MS));
    assert!(!should_flash(
        Some(1000.0),
        1000.0 + FLASH_GAP_MS - 1.0,
        FLASH_GAP_MS
    ));
    assert!(should_flash(
        Some(1000.0),
        1000.0 + FLASH_GAP_MS,
        FLASH_GAP_MS
    ));
    // a non-finite gap falls back to FLASH_GAP_MS
    assert!(should_flash(None, 1000.0, f64::NAN));
    assert!(!should_flash(Some(1000.0), 1300.0, f64::INFINITY));
    assert!(should_flash(Some(1000.0), 1400.0, f64::INFINITY));
}

#[test]
fn ambient_pace_follows_real_work_and_stops_when_disconnected() {
    assert!(energy_for(0, FxConnection::Connected) > 0.0);
    assert!(energy_for(3, FxConnection::Connected) > energy_for(1, FxConnection::Connected));
    assert_eq!(
        energy_for(50, FxConnection::Connected),
        energy_for(6, FxConnection::Connected),
        "pace is capped"
    );
    assert!(
        energy_for(4, FxConnection::Polling) < energy_for(4, FxConnection::Connected),
        "reconnecting is calmer"
    );
    for connection in [
        FxConnection::Disconnected,
        FxConnection::Unavailable,
        FxConnection::Stale,
    ] {
        assert_eq!(
            energy_for(5, connection),
            0.0,
            "{connection:?} must not look like activity"
        );
    }
    assert_close(energy_for(0, FxConnection::Connected), 0.22);
    assert_close(energy_for(6, FxConnection::Connected), 1.0);
    assert_close(energy_for(4, FxConnection::Polling), 0.62);
}

#[test]
fn field_density_and_ripple_size_stay_bounded() {
    assert_eq!(particle_count(0.0, 0.0, false), 12);
    assert_eq!(particle_count(4000.0, 3000.0, false), 72);
    assert_eq!(particle_count(4000.0, 3000.0, true), 36);
    assert_eq!(ripple_reach(2000.0, 300.0, false), 130.0);
    assert_eq!(ripple_reach(2000.0, 300.0, true), 190.0);
    assert_eq!(ripple_reach(10.0, 10.0, false), 40.0);
}

#[test]
fn commit_same_scope_state_shift_starts_ring_and_ripple() {
    let cases: [(&str, &str, Option<FxTone>, bool); 6] = [
        ("running", "running", None, false),
        ("running", "completed", Some(FxTone::Completed), true),
        ("running", "failed", Some(FxTone::Failed), true),
        ("running", "cancelled", Some(FxTone::Idle), false),
        ("", "dispatching", Some(FxTone::Running), false),
        ("running", "state-nobody-knows", None, false),
    ];
    for (from, to, tone, big) in cases {
        let mut fx = FxController::new(7);
        fx.commit(
            snap(
                "s",
                agents(&[("a", from, 100.0, 100.0, 200.0, 80.0)]),
                BTreeMap::new(),
            ),
            0.0,
        );
        let expected = if tone.is_some() { 2 } else { 0 }; // ring + ripple, or silence
        let started = fx.commit(
            snap(
                "s",
                agents(&[("a", to, 100.0, 100.0, 200.0, 80.0)]),
                BTreeMap::new(),
            ),
            1000.0,
        );
        assert_eq!(started, expected, "from={from} to={to}");
        let frame = fx.frame(1000.0, 0, FxConnection::Connected);
        if let Some(tone) = tone {
            assert_eq!(frame.shifting, vec![("a".to_owned(), tone)], "to={to}");
            assert_eq!(frame.ripples.len(), 1, "to={to}");
            let (ripple, k, eased) = &frame.ripples[0];
            assert_eq!(ripple.tone, tone);
            assert_eq!(ripple.center, (100.0, 100.0));
            assert_eq!(ripple.born_ms, 1000.0);
            assert_eq!(ripple.life_ms, if big { 1100.0 } else { 800.0 });
            assert_eq!(ripple.reach, ripple_reach(200.0, 80.0, big));
            assert_close(*k, 0.0);
            assert_close(*eased, 0.0);
        } else {
            assert!(
                frame.shifting.is_empty() && frame.ripples.is_empty(),
                "to={to}"
            );
        }
    }
}

#[test]
fn value_change_flashes_once_then_is_throttled_within_the_gap() {
    let mut fx = FxController::new(7);
    let commit = |fx: &mut FxController, text: &str, t: f64| {
        fx.commit(
            snap(
                "s",
                agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
                values(&[("a|task", text)]),
            ),
            t,
        )
    };
    assert_eq!(commit(&mut fx, "T1", 0.0), 0, "first paint is not news");
    assert_eq!(commit(&mut fx, "T2", 100.0), 1);
    assert_eq!(
        commit(&mut fx, "T2b", 100.0 + FLASH_GAP_MS - 1.0),
        0,
        "throttled inside the gap"
    );
    assert_eq!(
        commit(&mut fx, "T3", 100.0 + FLASH_GAP_MS),
        1,
        "past the gap"
    );
    // the second flash was born at 500: visible for FLASH_MS, then gone
    let born = 100.0 + FLASH_GAP_MS;
    assert!(
        fx.frame(born + FLASH_MS - 1.0, 0, FxConnection::Connected)
            .flashing
            .contains(&"a|task".to_owned())
    );
    assert!(
        !fx.frame(born + FLASH_MS, 0, FxConnection::Connected)
            .flashing
            .contains(&"a|task".to_owned())
    );
}

#[test]
fn shared_count_change_skips_shared_keys() {
    let mut fx = FxController::new(7);
    let snapshot = |shared: &[&str]| {
        snap(
            "s",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            shared
                .iter()
                .enumerate()
                .map(|(i, text)| (format!("shared|{i}"), (*text).to_owned()))
                .collect(),
        )
    };
    assert_eq!(fx.commit(snapshot(&["g1", "g2"]), 0.0), 0);
    // shared count 2 → 3 while a shared text changed: all shared|* keys are skipped
    assert_eq!(fx.commit(snapshot(&["g1x", "g2", "g3"]), 100.0), 0);
    assert!(
        fx.frame(100.0, 0, FxConnection::Connected)
            .flashing
            .is_empty()
    );
    // same count, changed text: the flash fires
    assert_eq!(fx.commit(snapshot(&["g1y", "g2", "g3"]), 600.0), 1);
    assert!(
        fx.frame(600.0, 0, FxConnection::Connected)
            .flashing
            .contains(&"shared|0".to_owned())
    );
}

#[test]
fn scope_change_is_a_new_picture_not_news() {
    let mut fx = FxController::new(7);
    fx.commit(
        snap(
            "projectA|live",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            values(&[("a|task", "T1")]),
        ),
        0.0,
    );
    // project switch: state and text changed at once, none of it is news
    assert_eq!(
        fx.commit(
            snap(
                "projectB|live",
                agents(&[("a", "completed", 0.0, 0.0, 10.0, 10.0)]),
                values(&[("a|task", "T2")]),
            ),
            100.0,
        ),
        0
    );
    let frame = fx.frame(100.0, 0, FxConnection::Connected);
    assert!(frame.flashing.is_empty() && frame.shifting.is_empty() && frame.ripples.is_empty());
    // the new picture settled: the next real shift is news again
    assert_eq!(
        fx.commit(
            snap(
                "projectB|live",
                agents(&[("a", "failed", 0.0, 0.0, 10.0, 10.0)]),
                values(&[("a|task", "T2")]),
            ),
            200.0,
        ),
        2
    );
}

#[test]
fn ripples_beyond_the_cap_drop_the_oldest() {
    let mut fx = FxController::new(7);
    let mut first = BTreeMap::new();
    let mut second = BTreeMap::new();
    for i in 0..MAX_RIPPLES + 1 {
        let id = format!("a{i:02}");
        let at = (i as f32 * 10.0, 0.0);
        first.insert(id.clone(), agent("running", at.0, at.1, 10.0, 10.0));
        second.insert(id, agent("completed", at.0, at.1, 10.0, 10.0));
    }
    fx.commit(snap("s", first, BTreeMap::new()), 0.0);
    fx.commit(snap("s", second, BTreeMap::new()), 1000.0);
    let frame = fx.frame(1000.0, 0, FxConnection::Connected);
    assert_eq!(frame.ripples.len(), MAX_RIPPLES, "the cap holds");
    // a00's ripple was dropped; the oldest survivor belongs to a01
    assert_eq!(frame.ripples[0].0.center, (10.0, 0.0));
    assert_eq!(frame.ripples[0].0.tone, FxTone::Completed);
}

#[test]
fn frame_expires_flashes_shifts_and_ripples_at_their_lifetimes() {
    let mut fx = FxController::new(7);
    fx.commit(
        snap(
            "s",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            values(&[("a|task", "T1")]),
        ),
        0.0,
    );
    // ring + ripple (big, 1100 ms) + flash, all born at 1000
    assert_eq!(
        fx.commit(
            snap(
                "s",
                agents(&[("a", "completed", 0.0, 0.0, 10.0, 10.0)]),
                values(&[("a|task", "T2")]),
            ),
            1000.0,
        ),
        3
    );
    let at = |fx: &mut FxController, t: f64| {
        let frame = fx.frame(t, 0, FxConnection::Connected);
        (
            frame.flashing.len(),
            frame.shifting.len(),
            frame.ripples.len(),
            fx.is_animating(t),
        )
    };
    // flash 900 ms < ring 950 ms < big ripple 1100 ms
    assert_eq!(at(&mut fx, 1899.0), (1, 1, 1, true));
    assert_eq!(at(&mut fx, 1900.0), (0, 1, 1, true));
    assert_eq!(at(&mut fx, 1949.0), (0, 1, 1, true));
    assert_eq!(at(&mut fx, 1950.0), (0, 0, 1, true));
    assert_eq!(at(&mut fx, 2099.0), (0, 0, 1, true));
    assert_eq!(at(&mut fx, 2100.0), (0, 0, 0, false));
}

#[test]
fn ripple_progress_and_eased_follow_the_formulas() {
    let mut fx = FxController::new(7);
    fx.commit(
        snap(
            "s",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            BTreeMap::new(),
        ),
        0.0,
    );
    fx.commit(
        snap(
            "s",
            agents(&[("a", "completed", 0.0, 0.0, 10.0, 10.0)]),
            BTreeMap::new(),
        ),
        1000.0,
    );
    // big ripple: life 1100 ms; at 1550 the progress is exactly half
    let (_, k, eased) = fx
        .frame(1550.0, 0, FxConnection::Connected)
        .ripples
        .remove(0);
    assert_close(k, 0.5);
    assert_close(eased, 0.875); // 1 - (1 - 0.5)^3
    // k stays below 1 until the ripple expires, and eased follows it
    let (_, k, eased) = fx
        .frame(2099.0, 0, FxConnection::Connected)
        .ripples
        .remove(0);
    assert!((0.0..1.0).contains(&k), "k={k}");
    assert_close(eased, 1.0 - (1.0 - k).powi(3));
}

#[test]
fn frame_energy_frozen_and_scan_follow_the_connection() {
    let mut fx = FxController::new(7);
    fx.resize(400.0, 300.0, false);
    // first frame: step is 0, the scan has not advanced yet
    let frame = fx.frame(0.0, 0, FxConnection::Connected);
    assert_close(frame.energy, 0.22);
    assert!(!frame.frozen);
    assert_close(frame.scan_y.unwrap(), -130.0);
    // connected: the scan advances 0.5 × step × (0.6 + energy) modulo height + 260
    let frame = fx.frame(50.1, 0, FxConnection::Connected); // step = min(3, 50.1/16.7) = 3
    assert_close(frame.scan_y.unwrap(), 0.5 * 3.0 * (0.6 + 0.22) - 130.0);
    // polling (reconnecting): lower pace, no scan band
    let frame = fx.frame(100.2, 4, FxConnection::Polling);
    assert_close(frame.energy, 0.62);
    assert!(!frame.frozen);
    assert_eq!(frame.scan_y, None);
    // sources that are not really connected freeze the field
    for connection in [
        FxConnection::Stale,
        FxConnection::Disconnected,
        FxConnection::Unavailable,
    ] {
        let frame = fx.frame(150.3, 5, connection);
        assert_eq!(frame.energy, 0.0);
        assert!(frame.frozen);
        assert_eq!(frame.scan_y, None);
    }
}

#[test]
fn spawned_particles_follow_the_js_distribution() {
    let mut fx = FxController::new(7);
    fx.resize(400.0, 300.0, false);
    // step 0 on the first frame: positions are exactly as spawned
    let frame = fx.frame(0.0, 0, FxConnection::Connected);
    assert_eq!(frame.particles.len(), particle_count(400.0, 300.0, false));
    for p in &frame.particles {
        assert!((0.0..400.0).contains(&p.x), "x={}", p.x);
        assert!((0.0..300.0).contains(&p.y), "y={}", p.y);
        assert!((-0.3..0.3).contains(&p.vx), "vx={}", p.vx);
        assert!((-0.3..0.3).contains(&p.vy), "vy={}", p.vy);
        assert!((0.6..1.7).contains(&p.r), "r={}", p.r);
    }
    let primary = frame.particles.iter().filter(|p| p.primary).count();
    assert!(
        primary > 0 && primary < frame.particles.len(),
        "tone mix {primary}/{}",
        frame.particles.len()
    );
}

#[test]
fn particles_wrap_at_the_field_edges() {
    let mut fx = FxController::new(42);
    fx.resize(200.0, 200.0, false); // 12 particles
    // six workers pace the field at energy 1.0; frames are 50.1 ms apart, so step = 3
    let mut wrapped = false;
    for i in 1..=200 {
        let frame = fx.frame(i as f64 * 50.1, 6, FxConnection::Connected);
        for p in &frame.particles {
            if p.x == -10.0 || p.x == 210.0 || p.y == -10.0 || p.y == 210.0 {
                wrapped = true;
            }
        }
    }
    assert!(wrapped, "a particle must wrap at -10 / size + 10");
}

#[test]
fn links_join_nearby_particles_with_fading_alpha() {
    let mut fx = FxController::new(7);
    fx.resize(60.0, 60.0, true); // 12 particles; the farthest pair is < LINK_REACH apart
    let frame = fx.frame(0.0, 0, FxConnection::Connected);
    let count = frame.particles.len();
    assert_eq!(
        frame.links.len(),
        count * (count - 1) / 2,
        "every pair joins"
    );
    for (i, j, alpha) in &frame.links {
        assert!(i < j, "pairs are ordered");
        let a = &frame.particles[*i];
        let b = &frame.particles[*j];
        let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
        assert!(d <= LINK_REACH);
        assert!(*alpha > 0.0 && *alpha <= 0.16, "alpha={alpha}");
        assert_close(*alpha, (1.0 - d / LINK_REACH) * 0.16);
    }
}

#[test]
fn resize_clamps_the_particle_count() {
    let mut fx = FxController::new(7);
    let count = |fx: &mut FxController| fx.frame(0.0, 0, FxConnection::Connected).particles.len();
    fx.resize(4000.0, 3000.0, false);
    assert_eq!(count(&mut fx), 72);
    fx.resize(4000.0, 3000.0, true);
    assert_eq!(
        count(&mut fx),
        36,
        "calm caps at 36, truncating keeps the oldest"
    );
    fx.resize(0.0, 0.0, false);
    assert_eq!(
        count(&mut fx),
        12,
        "the floor keeps 12 even for a zero area"
    );
    fx.resize(30.0, 30.0, false);
    assert_eq!(count(&mut fx), 12, "small areas also sit on the floor");
}

#[test]
fn same_seed_produces_identical_frames_and_other_seeds_diverge() {
    let run = |seed: u64| -> Vec<FxFrame> {
        let mut fx = FxController::new(seed);
        fx.resize(400.0, 300.0, false);
        fx.commit(
            snap(
                "s",
                agents(&[("a", "running", 100.0, 100.0, 200.0, 80.0)]),
                values(&[("a|task", "T1")]),
            ),
            0.0,
        );
        let mut frames = vec![fx.frame(50.1, 0, FxConnection::Connected)];
        fx.commit(
            snap(
                "s",
                agents(&[("a", "completed", 100.0, 100.0, 200.0, 80.0)]),
                values(&[("a|task", "T2")]),
            ),
            100.0,
        );
        frames.push(fx.frame(150.2, 2, FxConnection::Connected));
        frames.push(fx.frame(300.3, 2, FxConnection::Polling));
        frames
    };
    assert_eq!(run(123), run(123), "same seed, same frames");
    assert_ne!(run(123)[0], run(124)[0], "particles depend on the seed");
}

#[test]
fn is_animating_tracks_live_effects_only() {
    let mut fx = FxController::new(7);
    assert!(!fx.is_animating(0.0));
    fx.commit(
        snap(
            "s",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            BTreeMap::new(),
        ),
        0.0,
    );
    fx.commit(
        snap(
            "s",
            agents(&[("a", "queued", 0.0, 0.0, 10.0, 10.0)]),
            values(&[("a|task", "T2")]),
        ),
        0.0,
    );
    // flash 900 < ripple 800… the ring at 950 ms outlives everything here
    assert!(fx.is_animating(0.0));
    assert!(fx.is_animating(949.0));
    assert!(!fx.is_animating(950.0));
}

#[test]
fn clear_forgets_everything() {
    let mut fx = FxController::new(7);
    fx.resize(200.0, 200.0, false);
    fx.commit(
        snap(
            "s",
            agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
            BTreeMap::new(),
        ),
        0.0,
    );
    fx.commit(
        snap(
            "s",
            agents(&[("a", "completed", 0.0, 0.0, 10.0, 10.0)]),
            values(&[("a|task", "T2")]),
        ),
        100.0,
    );
    assert!(fx.is_animating(100.0));
    fx.clear();
    let frame = fx.frame(100.0, 0, FxConnection::Connected);
    assert!(frame.flashing.is_empty() && frame.shifting.is_empty() && frame.ripples.is_empty());
    assert!(frame.particles.is_empty());
    assert!(!fx.is_animating(100.0));
    // a cleared controller records the next picture before it reports news again
    assert_eq!(
        fx.commit(
            snap(
                "s",
                agents(&[("a", "failed", 0.0, 0.0, 10.0, 10.0)]),
                values(&[])
            ),
            200.0
        ),
        0
    );
    assert_eq!(
        fx.commit(
            snap(
                "s",
                agents(&[("a", "running", 0.0, 0.0, 10.0, 10.0)]),
                values(&[])
            ),
            300.0
        ),
        2
    );
}
