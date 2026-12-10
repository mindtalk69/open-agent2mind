//! Rust port of the `drawArchEdges` geometry checks for slice S2a.
//!
//! Every edge point below is hand-computed from the JS source
//! (`drawArchEdges`, agent2mind `public/app.js` L8576-8640) and the formulas in
//! the `layout_map` doc comment, using MAP_CARD = 304, MAP_GAP = 24,
//! MAP_PAD = 40, COMMAND_H = 208, CARD_H = 176, GATE_W/H = 360/96,
//! SHELL_GAP = GATE_GAP = 56, BUS_DROP = 27, GATE_BUS_RISE = 28.

#[path = "../src/arch_layout.rs"]
mod arch_layout;
#[path = "../src/arch_model.rs"]
mod arch_model;

use arch_layout::{
    CARD_H, COMMAND_H, CommandPanel, EdgeKind, GATE_GAP, GATE_H, GATE_W, MapHit, MapLayout,
    ROUTE_RADIUS, SHELL_GAP, fit_cols, hit_test, layout_map,
};
use arch_model::{MAP_CARD, MAP_GAP, MAP_PAD, route_path};

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

fn assert_point(actual: (f32, f32), expected: (f32, f32)) {
    assert_close(actual.0, expected.0);
    assert_close(actual.1, expected.1);
}

fn assert_points(actual: &[(f32, f32)], expected: &[(f32, f32)]) {
    assert_eq!(actual.len(), expected.len(), "point count");
    for (got, want) in actual.iter().zip(expected.iter()) {
        assert_point(*got, *want);
    }
}

/// Shell spans the inner width; the four panels split it evenly with MAP_GAP.
fn check_shell_and_panels(layout: &MapLayout) {
    assert_close(layout.shell.x, MAP_PAD);
    assert_close(layout.shell.y, MAP_PAD);
    assert_close(layout.shell.w, layout.width - 2.0 * MAP_PAD);
    assert_close(layout.shell.h, COMMAND_H);
    let kinds = [
        CommandPanel::Orchestrator,
        CommandPanel::Hermes,
        CommandPanel::Jev,
        CommandPanel::Reviewer,
    ];
    let panel_w = (layout.shell.w - 3.0 * MAP_GAP) / 4.0;
    for (i, (kind, rect)) in layout.panels.iter().enumerate() {
        assert_eq!(*kind, kinds[i]);
        assert_close(rect.x, layout.shell.x + i as f32 * (panel_w + MAP_GAP));
        assert_close(rect.y, layout.shell.y);
        assert_close(rect.w, panel_w);
        assert_close(rect.h, COMMAND_H);
        if i > 0 {
            assert_close(rect.x - layout.panels[i - 1].1.right(), MAP_GAP);
        }
    }
    assert_close(layout.panels[3].1.right(), layout.shell.right());
}

/// Cards sit at column `i % cols`, row `i / cols`; the gate is centred below.
fn check_cards_and_gate(layout: &MapLayout, agents: &[&str], cols: u32) {
    assert_eq!(layout.cols, cols);
    assert_eq!(layout.cards.len(), agents.len());
    for (i, (id, rect)) in layout.cards.iter().enumerate() {
        assert_eq!(id, agents[i]);
        let col = (i as u32 % cols) as f32;
        let row = (i as u32 / cols) as f32;
        assert_close(rect.x, MAP_PAD + col * (MAP_CARD + MAP_GAP));
        assert_close(
            rect.y,
            layout.shell.bottom() + SHELL_GAP + row * (CARD_H + MAP_GAP),
        );
        assert_close(rect.w, MAP_CARD);
        assert_close(rect.h, CARD_H);
    }
    assert_close(layout.gate.w, GATE_W);
    assert_close(layout.gate.h, GATE_H);
    assert_close(layout.gate.center_x(), layout.width / 2.0);
    let content_bottom = layout
        .cards
        .iter()
        .map(|(_, rect)| rect.bottom())
        .fold(layout.shell.bottom(), f32::max);
    assert_close(layout.gate.y, content_bottom + GATE_GAP);
    assert_close(layout.height, layout.gate.bottom() + MAP_PAD);
}

#[test]
fn fit_cols_steps_through_each_threshold() {
    // need(cols) = 2 * MAP_PAD + cols * MAP_CARD + (cols - 1) * MAP_GAP:
    // 384, 712, 1040, 1368.
    let cases = [
        (383.0, 1),
        (384.0, 1),
        (385.0, 1),
        (711.0, 1),
        (712.0, 2),
        (713.0, 2),
        (1039.0, 2),
        (1040.0, 3),
        (1041.0, 3),
        (1367.0, 3),
        (1368.0, 4),
        (1369.0, 4),
    ];
    for (width, expected) in cases {
        assert_eq!(fit_cols(width, 10), expected, "width={width}");
    }
}

#[test]
fn fit_cols_caps_at_card_count_and_rejects_garbage() {
    assert_eq!(fit_cols(100_000.0, 2), 2);
    assert_eq!(fit_cols(100_000.0, 1), 1);
    assert_eq!(fit_cols(100_000.0, 0), 1);
    assert_eq!(fit_cols(0.0, 5), 1);
    assert_eq!(fit_cols(-50.0, 5), 1);
    assert_eq!(fit_cols(f32::NAN, 5), 1);
    assert_eq!(fit_cols(f32::INFINITY, 5), 1);
    assert_eq!(fit_cols(f32::NEG_INFINITY, 5), 1);
}

#[test]
fn empty_map_has_shell_gate_and_no_routes() {
    let layout = layout_map(&[], 2);
    assert_close(layout.width, 760.0);
    check_shell_and_panels(&layout);
    check_cards_and_gate(&layout, &[], 2);
    // Gate sits GATE_GAP below the shell: 248 + 56 = 304; height 304 + 96 + 40.
    assert_close(layout.gate.y, 304.0);
    assert_close(layout.height, 440.0);
    assert!(layout.edges.is_empty());
    assert_eq!(layout.labels, None);
}

#[test]
fn single_card_layout_matches_hand_computation() {
    let layout = layout_map(&["solo"], 1);
    assert_close(layout.width, 760.0);
    check_shell_and_panels(&layout);
    check_cards_and_gate(&layout, &["solo"], 1);
    assert_close(layout.cards[0].1.x, 40.0);
    assert_close(layout.cards[0].1.y, 304.0);
    // Last card bottom 480 + GATE_GAP; height 536 + 96 + 40 = 672.
    assert_close(layout.gate.y, 536.0);
    assert_close(layout.height, 672.0);

    // Hermes panel: x = 40 + (152 + 24) = 216, w = (680 - 72) / 4 = 152,
    // orX = 292; shellBottom = 248; busY = 275.
    // channel = max(13, 40 - 13 - 0) = 27; rowTop = 304 - 16 = 288; cx = 192.
    assert_points(
        &layout.edges[0].points,
        &[
            (292.0, 248.0),
            (292.0, 275.0),
            (27.0, 275.0),
            (27.0, 288.0),
            (192.0, 288.0),
            (192.0, 304.0),
        ],
    );
    // gateX = 200 + 180 = 380; gateBusY = 536 - 28 = 508; bottom = 480;
    // rc = min(747, 344 + 13 + 0) = 357.
    assert_points(
        &layout.edges[1].points,
        &[
            (192.0, 480.0),
            (192.0, 492.0),
            (357.0, 492.0),
            (357.0, 508.0),
            (380.0, 508.0),
            (380.0, 536.0),
        ],
    );
    assert_eq!(layout.labels, Some(((301.0, 268.0), (389.0, 501.0))));
}

#[test]
fn three_cards_at_two_columns_cover_both_columns() {
    let agents = ["a", "b", "c"];
    let layout = layout_map(&agents, 2);
    assert_close(layout.width, 760.0);
    check_shell_and_panels(&layout);
    check_cards_and_gate(&layout, &agents, 2);
    // Rows: a(40, 304) b(368, 304) / c(40, 504); gate 680 + 56 = 736.
    assert_close(layout.gate.y, 736.0);
    assert_close(layout.height, 872.0);
    assert_eq!(layout.labels, Some(((301.0, 268.0), (389.0, 701.0))));

    let keys: Vec<&str> = layout.edges.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "dispatch:a",
            "result:a",
            "dispatch:b",
            "result:b",
            "dispatch:c",
            "result:c"
        ]
    );
    let kinds: Vec<EdgeKind> = layout.edges.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [
            EdgeKind::Dispatch,
            EdgeKind::Result,
            EdgeKind::Dispatch,
            EdgeKind::Result,
            EdgeKind::Dispatch,
            EdgeKind::Result,
        ]
    );
    for (edge, agent) in layout.edges.iter().zip(["a", "a", "b", "b", "c", "c"]) {
        assert_eq!(edge.agent, agent);
    }

    // Column-1 card "b": channel = 368 - 13 - 1 * 2 = 353, cx = 520.
    // The per-column x2 offset shows against column-0 card "a" (27):
    // 353 - 27 = 326 = 328 (card stride) - 2.
    assert_points(
        &layout.edges[2].points,
        &[
            (292.0, 248.0),
            (292.0, 275.0),
            (353.0, 275.0),
            (353.0, 288.0),
            (520.0, 288.0),
            (520.0, 304.0),
        ],
    );
    // rc = min(760 - 13, 672 + 13 + 1 * 2) = 687; gateBusY = 736 - 28 = 708.
    assert_points(
        &layout.edges[3].points,
        &[
            (520.0, 480.0),
            (520.0, 492.0),
            (687.0, 492.0),
            (687.0, 708.0),
            (380.0, 708.0),
            (380.0, 736.0),
        ],
    );
    // Row-1 card "c": rowTop = 504 - 16 = 488; bottom leg starts at 680.
    assert_points(
        &layout.edges[4].points,
        &[
            (292.0, 248.0),
            (292.0, 275.0),
            (27.0, 275.0),
            (27.0, 488.0),
            (192.0, 488.0),
            (192.0, 504.0),
        ],
    );
    assert_points(
        &layout.edges[5].points,
        &[
            (192.0, 680.0),
            (192.0, 692.0),
            (357.0, 692.0),
            (357.0, 708.0),
            (380.0, 708.0),
            (380.0, 736.0),
        ],
    );
}

#[test]
fn seven_cards_at_three_columns_use_all_columns() {
    let agents = ["n0", "n1", "n2", "n3", "n4", "n5", "n6"];
    let layout = layout_map(&agents, 3);
    // map_world_width(3) = 40 + 912 + 48 = 1000, plus MAP_PAD = 1040.
    assert_close(layout.width, 1040.0);
    check_shell_and_panels(&layout);
    check_cards_and_gate(&layout, &agents, 3);
    // Last row holds n6 alone at (40, 704); gate 880 + 56 = 936.
    assert_close(layout.cards[6].1.x, 40.0);
    assert_close(layout.cards[6].1.y, 704.0);
    assert_close(layout.gate.x, 340.0);
    assert_close(layout.gate.y, 936.0);
    assert_close(layout.height, 1072.0);
    assert_eq!(layout.edges.len(), 14);
    // Hermes panel: x = 40 + (222 + 24) = 286, w = (960 - 72) / 4 = 222.
    assert_eq!(layout.labels, Some(((406.0, 268.0), (529.0, 901.0))));

    // Column-2 card "n2" at (696, 304): channel = 696 - 13 - 2 * 2 = 679.
    assert_points(
        &layout.edges[4].points,
        &[
            (397.0, 248.0),
            (397.0, 275.0),
            (679.0, 275.0),
            (679.0, 288.0),
            (848.0, 288.0),
            (848.0, 304.0),
        ],
    );
    // rc = min(1040 - 13, 1000 + 13 + 2 * 2) = 1017; gateBusY = 936 - 28.
    assert_points(
        &layout.edges[5].points,
        &[
            (848.0, 480.0),
            (848.0, 492.0),
            (1017.0, 492.0),
            (1017.0, 908.0),
            (520.0, 908.0),
            (520.0, 936.0),
        ],
    );
}

#[test]
fn edge_channels_respect_the_js_clamps() {
    for cols in [1, 2, 3, 4] {
        let agents: Vec<String> = (0..9).map(|i| format!("a{i}")).collect();
        let refs: Vec<&str> = agents.iter().map(String::as_str).collect();
        let layout = layout_map(&refs, cols);
        assert_eq!(layout.edges.len(), 18);
        for (i, chunk) in layout.edges.chunks(2).enumerate() {
            let column = (i as u32 % cols.max(1)) as f32;
            let (_, card) = &layout.cards[i];
            let channel = (card.x - 13.0 - column * 2.0).max(13.0);
            let rc = (card.right() + 13.0 + column * 2.0).min(layout.width - 13.0);
            assert!(channel >= 13.0);
            assert!(rc <= layout.width - 13.0);
            assert_close(chunk[0].points[2].0, channel);
            assert_close(chunk[0].points[3].0, channel);
            assert_close(chunk[1].points[2].0, rc);
            assert_close(chunk[1].points[3].0, rc);
            assert_eq!(chunk[0].points.len(), 6);
            assert_eq!(chunk[1].points.len(), 6);
        }
    }
}

#[test]
fn dispatch_routes_round_cleanly_through_route_path() {
    let layout = layout_map(&["solo"], 1);
    let segs = route_path(&layout.edges[0].points, ROUTE_RADIUS);
    assert!(!segs.is_empty());
    assert_eq!(
        segs.first(),
        Some(&arch_model::RouteSeg::Move(292.0, 248.0))
    );
    assert_eq!(segs.last(), Some(&arch_model::RouteSeg::Line(192.0, 304.0)));
    assert!(
        segs.iter()
            .any(|seg| matches!(seg, arch_model::RouteSeg::Quad(_, _))),
        "corners should round, got {segs:?}"
    );
}

#[test]
fn hit_test_finds_panels_cards_gate_and_gaps() {
    let layout = layout_map(&["a", "b", "c"], 2);
    assert_eq!(
        hit_test(&layout, 100.0, 100.0),
        Some(MapHit::Panel(CommandPanel::Orchestrator))
    );
    assert_eq!(
        hit_test(&layout, 292.0, 100.0),
        Some(MapHit::Panel(CommandPanel::Hermes))
    );
    assert_eq!(
        hit_test(&layout, 500.0, 100.0),
        Some(MapHit::Panel(CommandPanel::Jev))
    );
    assert_eq!(
        hit_test(&layout, 650.0, 100.0),
        Some(MapHit::Panel(CommandPanel::Reviewer))
    );
    // Card "b" spans x 368..672, y 304..480.
    assert_eq!(
        hit_test(&layout, 520.0, 392.0),
        Some(MapHit::Card("b".to_string()))
    );
    // Gate spans x 200..560, y 736..832.
    assert_eq!(hit_test(&layout, 380.0, 784.0), Some(MapHit::Gate));
    // Bus gap between the shell (bottom 248) and the first card row (top 304).
    assert_eq!(hit_test(&layout, 100.0, 260.0), None);
    // Card gap between columns: x 344..368 at card height.
    assert_eq!(hit_test(&layout, 356.0, 392.0), None);
    // Outside the world.
    assert_eq!(hit_test(&layout, -10.0, -10.0), None);
    assert_eq!(
        hit_test(&layout, layout.width + 5.0, layout.height + 5.0),
        None
    );
}

#[test]
fn hit_test_finds_gate_with_no_cards() {
    let layout = layout_map(&[], 2);
    assert_eq!(hit_test(&layout, 380.0, 352.0), Some(MapHit::Gate));
    assert_eq!(hit_test(&layout, 100.0, 260.0), None);
}

#[test]
fn rect_helpers_report_center_and_far_edges() {
    let rect = arch_layout::Rect {
        x: 10.0,
        y: 20.0,
        w: 30.0,
        h: 40.0,
    };
    assert_close(rect.center_x(), 25.0);
    assert_close(rect.bottom(), 60.0);
    assert_close(rect.right(), 40.0);
}
