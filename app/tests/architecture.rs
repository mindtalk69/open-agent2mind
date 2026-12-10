#[path = "../src/architecture.rs"]
mod architecture;
#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;

use std::collections::BTreeSet;

use a2m_api::Notice;
use architecture::{
    ArchGraph, ArchLayout, ArchNode, ArchNodeKind, ArchTone, GAP_X, GAP_Y, NODE_H, NODE_W,
    build_graph, layout,
};
use state::{AgentStatus, DocPresence, FleetRow, KeyState, ProjectRow, ProviderRow};

fn project(workers: &[&str]) -> ProjectRow {
    ProjectRow {
        name: "project".into(),
        orchestrator: "lead".into(),
        workers: workers.iter().map(|name| (*name).into()).collect(),
        docs: std::array::from_fn(|_| DocPresence::Unknown),
        stale_lanes: 0,
        has_lanes: !workers.is_empty(),
        in_apply: false,
    }
}

fn agent(name: &str, lane: &str, provider: &str, ready: bool, busy: bool) -> FleetRow {
    FleetRow {
        agent: name.into(),
        model: format!("{name}-model"),
        lane: lane.into(),
        ready,
        busy,
        provider: provider.into(),
        status: AgentStatus::Ready,
        merged_7d: None,
        flags: None,
        command: None,
        provider_order: Vec::new(),
    }
}

fn provider(id: &str, key_state: KeyState) -> ProviderRow {
    ProviderRow {
        id: id.into(),
        label: format!("Provider {id}"),
        key_state,
        model_count: 7,
        endpoint: Some("https://example.test/api".into()),
        masked_key: None,
        key_source: None,
        fingerprint: None,
        last_checked: Some("2026-12-10T00:00:00Z".into()),
        bound_agents: Vec::new(),
        models: Vec::new(),
    }
}

fn notice(agent: Option<&str>, project: Option<&str>, dismissed: bool) -> Notice {
    Notice {
        id: "notice".into(),
        at: "2026-12-10T00:00:00Z".into(),
        kind: None,
        severity: None,
        title: None,
        agent: agent.map(str::to_owned),
        project: project.map(str::to_owned),
        dismissed,
        extra: Default::default(),
    }
}

fn node<'a>(graph: &'a ArchGraph, id: &str) -> &'a ArchNode {
    graph.nodes.iter().find(|node| node.id == id).unwrap()
}

fn details(rows: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
    rows.iter()
        .map(|(key, value)| ((*key).into(), value.map(str::to_owned)))
        .collect()
}

#[test]
fn agents_follow_lanes_then_worker_order_with_missing_workers_last() {
    let fleet = [
        agent("alpha", "z", "p", true, false),
        agent("beta", "a", "p", true, false),
        agent("zeta", "a", "p", true, false),
        agent("empty-lane", "", "p", true, false),
    ];
    let graph = build_graph(
        &project(&[
            "missing-z",
            "alpha",
            "zeta",
            "missing-a",
            "beta",
            "empty-lane",
            "zeta",
        ]),
        &fleet,
        &[],
        &[],
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == ArchNodeKind::Agent)
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        [
            "agent:empty-lane",
            "agent:zeta",
            "agent:beta",
            "agent:alpha",
            "agent:missing-z",
            "agent:missing-a"
        ]
    );
}

#[test]
fn providers_follow_first_user_in_lane_sorted_agent_order() {
    let fleet = [
        agent("first-worker", "z", "a", true, false),
        agent("second-worker", "a", "z", true, false),
        agent("third-worker", "a", "b", true, false),
        agent("shared", "b", "z", true, false),
    ];
    let graph = build_graph(
        &project(&["first-worker", "second-worker", "third-worker", "shared"]),
        &fleet,
        &[
            provider("a", KeyState::Accepted),
            provider("z", KeyState::Accepted),
        ],
        &[],
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == ArchNodeKind::Provider)
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["provider:z", "provider:b", "provider:a"]
    );
}

#[test]
fn blank_provider_has_no_node_or_edge_and_no_detail_value() {
    for id in ["", " ", "\t\n", "\u{2003}"] {
        let graph = build_graph(
            &project(&["worker"]),
            &[agent("worker", "core", id, true, false)],
            &[provider(id, KeyState::Accepted)],
            &[],
        );
        assert!(
            !graph
                .nodes
                .iter()
                .any(|node| node.kind == ArchNodeKind::Provider)
        );
        assert!(!graph.edges.iter().any(|edge| edge.from == "agent:worker"));
        assert_eq!(
            node(&graph, "agent:worker").detail[2],
            ("Provider".into(), None)
        );
        assert!(graph.edges.iter().any(|edge| edge.to == "agent:worker"));
    }
}

#[test]
fn lanes_show_singular_and_plural_distinct_project_agent_counts() {
    let graph = build_graph(
        &project(&["one", "two", "three", "two"]),
        &[
            agent("one", "a", "p", true, false),
            agent("two", "b", "p", true, false),
            agent("three", "b", "p", true, false),
            agent("outsider", "a", "p", true, false),
        ],
        &[],
        &[],
    );
    assert_eq!(node(&graph, "lane:a").sub.as_deref(), Some("1 agent"));
    assert_eq!(node(&graph, "lane:b").sub.as_deref(), Some("2 agents"));
}

#[test]
fn sample_topology_has_exact_ids_counts_and_project_connections() {
    let projects = sample::projects().unwrap();
    let fleet = sample::fleet().unwrap();
    let providers = sample::providers().unwrap();
    let project = &projects[0];
    let graph = build_graph(project, &fleet, &providers, &[]);
    assert_eq!(graph.nodes.len(), 33);
    assert_eq!(graph.edges.len(), 34);

    let mut ids: Vec<String> = ["coord:opus-lead", "coord:hermes", "coord:jev"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    ids.extend(
        [
            "API & integration",
            "UI & frontend",
            "core implementation",
            "docs",
            "long-tail fixes",
            "research",
            "review & second opinion",
            "tests & CI",
        ]
        .map(|name| format!("lane:{name}")),
    );
    ids.extend(
        [
            "opencode",
            "agy",
            "codex",
            "copilot",
            "goose",
            "kimi",
            "amp",
            "muse",
            "dsh",
            "grok",
            "codebuddy",
            "pi",
        ]
        .map(|name| format!("agent:{name}")),
    );
    ids.extend(
        [
            "opencode-go",
            "Google",
            "native",
            "GitHub",
            "azure-openai",
            "moonshot",
            "anthropic",
            "deepseek",
            "Moonshot",
            "Azure",
        ]
        .map(|name| format!("provider:{name}")),
    );
    assert_eq!(
        graph.nodes.iter().map(|node| &node.id).collect::<Vec<_>>(),
        ids.iter().collect::<Vec<_>>()
    );
    let edges: BTreeSet<_> = graph
        .edges
        .iter()
        .map(|edge| (edge.from.clone(), edge.to.clone()))
        .collect();
    assert_eq!(edges.len(), graph.edges.len());
    assert!(edges.contains(&("coord:opus-lead".into(), "coord:hermes".into())));
    assert!(edges.contains(&("coord:opus-lead".into(), "coord:jev".into())));
    for name in &project.workers {
        let row = fleet.iter().find(|row| &row.agent == name).unwrap();
        assert!(edges.contains(&("coord:hermes".into(), format!("lane:{}", row.lane))));
        assert!(edges.contains(&(format!("lane:{}", row.lane), format!("agent:{name}"))));
        assert!(edges.contains(&(
            format!("agent:{name}"),
            format!("provider:{}", row.provider)
        )));
    }
    assert!(
        graph
            .edges
            .iter()
            .all(|edge| ids.contains(&edge.from) && ids.contains(&edge.to))
    );
    assert!(graph.nodes.iter().all(|node| !node.ring));
    assert_eq!(node(&graph, "agent:codex").tone, ArchTone::Running);
    assert_eq!(node(&graph, "agent:dsh").tone, ArchTone::Ok);
    assert_eq!(
        node(&graph, "lane:core implementation").detail,
        details(&[("Agents", Some("5"))])
    );
    assert_eq!(node(&graph, "provider:Google").tone, ArchTone::Idle);
    assert_eq!(node(&graph, "provider:deepseek").tone, ArchTone::Ok);
}

#[test]
fn agent_and_single_agent_lane_tones_use_busy_before_readiness() {
    for (ready, busy, expected) in [
        (true, true, ArchTone::Running),
        (false, true, ArchTone::Running),
        (true, false, ArchTone::Ok),
        (false, false, ArchTone::Failed),
    ] {
        let fleet = [agent("worker", "core", "p", ready, busy)];
        let graph = build_graph(&project(&["worker"]), &fleet, &[], &[]);
        assert_eq!(node(&graph, "agent:worker").tone, expected);
        assert_eq!(node(&graph, "lane:core").tone, expected);
    }
}

#[test]
fn lane_tone_aggregates_only_project_workers_in_that_lane() {
    let mut fleet = [
        agent("one", "core", "p", false, false),
        agent("two", "core", "p", true, false),
        agent("outsider", "core", "p", true, true),
        agent("other-lane", "tail", "p", true, true),
    ];
    let project = project(&["one", "two", "other-lane"]);
    for (ready, busy, expected) in [
        (true, false, ArchTone::Ok),
        (false, false, ArchTone::Failed),
        (false, true, ArchTone::Running),
    ] {
        fleet[1].ready = ready;
        fleet[1].busy = busy;
        let graph = build_graph(&project, &fleet, &[], &[]);
        let lane = node(&graph, "lane:core");
        assert_eq!(lane.tone, expected);
        assert_eq!(lane.detail, details(&[("Agents", Some("2"))]));
        assert_eq!(node(&graph, "lane:tail").tone, ArchTone::Running);
    }
}

#[test]
fn agent_details_come_from_the_fleet_row() {
    for (status, text) in [
        (AgentStatus::Ready, "Ready"),
        (AgentStatus::ModelDrift, "Model drift"),
        (AgentStatus::NeedsSetup, "Needs setup"),
    ] {
        let mut row = agent("worker", "core", "p", true, false);
        row.status = status;
        let graph = build_graph(&project(&["worker"]), &[row], &[], &[]);
        let worker = node(&graph, "agent:worker");
        assert_eq!(worker.label, "worker");
        assert_eq!(worker.sub.as_deref(), Some("worker-model"));
        assert_eq!(
            worker.detail,
            details(&[
                ("Model", Some("worker-model")),
                ("Lane", Some("core")),
                ("Provider", Some("p")),
                ("Status", Some(text)),
            ])
        );
    }
}

#[test]
fn provider_tones_labels_and_details_use_the_exact_provider_id() {
    for (state, text, tone) in [
        (KeyState::Accepted, "Accepted", ArchTone::Ok),
        (KeyState::Rejected, "Rejected", ArchTone::Failed),
        (KeyState::Unknown, "Unknown", ArchTone::Idle),
    ] {
        let graph = build_graph(
            &project(&["worker"]),
            &[agent("worker", "core", "p", true, false)],
            &[provider("p", state)],
            &[],
        );
        let provider = node(&graph, "provider:p");
        assert_eq!(provider.label, "Provider p");
        assert_eq!(provider.tone, tone);
        assert_eq!(
            provider.detail,
            details(&[
                ("Key state", Some(text)),
                ("Endpoint", Some("https://example.test/api")),
                ("Last checked", Some("2026-12-10T00:00:00Z")),
                ("Models", Some("7")),
            ])
        );
    }
}

#[test]
fn missing_provider_keeps_its_binding_but_no_invented_details() {
    let graph = build_graph(
        &project(&["worker"]),
        &[agent("worker", "core", "P", true, false)],
        &[provider("p", KeyState::Accepted)],
        &[],
    );
    let provider = node(&graph, "provider:P");
    assert_eq!(provider.label, "P");
    assert_eq!(provider.tone, ArchTone::Idle);
    assert_eq!(provider.sub, None);
    assert_eq!(
        provider.detail,
        details(&[
            ("Key state", None),
            ("Endpoint", None),
            ("Last checked", None),
            ("Models", None),
        ])
    );
    assert!(!graph.nodes.iter().any(|node| node.id == "provider:p"));
    assert!(
        graph
            .edges
            .iter()
            .any(|edge| edge.from == "agent:worker" && edge.to == "provider:P")
    );
}

#[test]
fn absent_optional_provider_fields_remain_none() {
    let mut row = provider("p", KeyState::Accepted);
    row.endpoint = None;
    row.last_checked = None;
    let graph = build_graph(
        &project(&["worker"]),
        &[agent("worker", "core", "p", true, false)],
        &[row],
        &[],
    );
    assert_eq!(
        node(&graph, "provider:p").detail,
        details(&[
            ("Key state", Some("Accepted")),
            ("Endpoint", None),
            ("Last checked", None),
            ("Models", Some("7")),
        ])
    );
}

#[test]
fn missing_fleet_worker_stays_idle_without_invented_connections() {
    let graph = build_graph(
        &project(&["missing"]),
        &[agent("outsider", "core", "p", true, true)],
        &[],
        &[],
    );
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 2);
    let worker = node(&graph, "agent:missing");
    assert_eq!(worker.sub, None);
    assert_eq!(worker.tone, ArchTone::Idle);
    assert_eq!(
        worker.detail,
        details(&[
            ("Model", None),
            ("Lane", None),
            ("Provider", None),
            ("Status", None)
        ])
    );
}

#[test]
fn rings_require_an_undismissed_notice_for_this_agent_and_project() {
    let mut project = project(&["worker", "other"]);
    project.orchestrator = "worker".into();
    for (notice, ring) in [
        (notice(Some("worker"), None, false), true),
        (notice(Some("worker"), Some("project"), false), true),
        (notice(Some("worker"), Some("elsewhere"), false), false),
        (notice(Some("worker"), Some("project"), true), false),
        (notice(Some("worker"), None, true), false),
        (notice(Some("agent:worker"), None, false), false),
        (notice(Some("outsider"), None, false), false),
        (notice(None, Some("project"), false), false),
    ] {
        let graph = build_graph(
            &project,
            &[agent("worker", "core", "p", true, false)],
            &[],
            &[notice],
        );
        assert_eq!(node(&graph, "agent:worker").ring, ring);
        assert!(
            graph
                .nodes
                .iter()
                .filter(|node| node.id != "agent:worker")
                .all(|node| !node.ring)
        );
    }
    let graph = build_graph(
        &project,
        &[],
        &[],
        &[
            notice(Some("worker"), None, true),
            notice(Some("worker"), Some("project"), false),
        ],
    );
    assert!(node(&graph, "agent:worker").ring);
}

#[test]
fn coordinators_are_idle_and_deduplicated_when_also_the_orchestrator() {
    for orchestrator in ["lead", "hermes", "jev"] {
        let mut project = project(&[]);
        project.orchestrator = orchestrator.into();
        let graph = build_graph(&project, &[], &[], &[]);
        let count = if orchestrator == "lead" { 3 } else { 2 };
        assert_eq!(graph.nodes.len(), count);
        assert_eq!(graph.edges.len(), count - 1);
        assert_eq!(
            graph
                .nodes
                .iter()
                .map(|node| &node.id)
                .collect::<BTreeSet<_>>()
                .len(),
            count
        );
        for coordinator in &graph.nodes {
            assert_eq!(coordinator.kind, ArchNodeKind::Coordinator);
            assert_eq!(coordinator.tone, ArchTone::Idle);
            assert_eq!(coordinator.sub, None);
            assert!(!coordinator.ring);
            assert_eq!(coordinator.detail.len(), 1);
            assert_eq!(coordinator.detail[0].0, "Role");
            assert!(coordinator.detail[0].1.is_some());
        }
        assert!(graph.edges.iter().all(|edge| edge.from != edge.to));
    }
}

#[test]
fn repeated_workers_and_shared_bindings_do_not_duplicate_nodes_or_edges() {
    let fleet = [
        agent("two", "core", "p", true, false),
        agent("one", "core", "p", true, false),
        agent("one", "core", "p", true, false),
    ];
    let graph = build_graph(&project(&["one", "two", "one"]), &fleet, &[], &[]);
    assert_eq!(graph.nodes.len(), 7);
    assert_eq!(graph.edges.len(), 7);
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == ArchNodeKind::Agent)
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>(),
        ["agent:one", "agent:two"]
    );
    assert_eq!(
        node(&graph, "lane:core").detail,
        details(&[("Agents", Some("2"))])
    );
    assert_eq!(
        graph
            .edges
            .iter()
            .map(|edge| (&edge.from, &edge.to))
            .collect::<BTreeSet<_>>()
            .len(),
        graph.edges.len()
    );
}

#[test]
fn graph_is_deterministic_and_independent_of_fleet_and_provider_order() {
    let project = &sample::projects().unwrap()[0];
    let mut fleet = sample::fleet().unwrap();
    let mut providers = sample::providers().unwrap();
    let notices = [notice(Some("codex"), None, false)];
    let expected = build_graph(project, &fleet, &providers, &notices);
    assert_eq!(expected, build_graph(project, &fleet, &providers, &notices));
    fleet.reverse();
    providers.reverse();
    assert_eq!(expected, build_graph(project, &fleet, &providers, &notices));
}

fn layout_graph() -> ArchGraph {
    let kinds = [
        ArchNodeKind::Provider,
        ArchNodeKind::Agent,
        ArchNodeKind::Coordinator,
        ArchNodeKind::Lane,
        ArchNodeKind::Coordinator,
        ArchNodeKind::Agent,
        ArchNodeKind::Lane,
        ArchNodeKind::Agent,
        ArchNodeKind::Coordinator,
        ArchNodeKind::Agent,
    ];
    ArchGraph {
        nodes: kinds
            .into_iter()
            .enumerate()
            .map(|(index, kind)| ArchNode {
                id: index.to_string(),
                kind,
                label: index.to_string(),
                sub: None,
                tone: ArchTone::Idle,
                ring: false,
                detail: Vec::new(),
            })
            .collect(),
        edges: Vec::new(),
    }
}

fn assert_rectangles(graph: &ArchGraph, layout: &ArchLayout) {
    assert_eq!(layout.placed.len(), graph.nodes.len());
    for (index, (node, placed)) in graph.nodes.iter().zip(&layout.placed).enumerate() {
        assert_eq!(node.id, placed.id);
        assert_eq!((placed.w, placed.h), (NODE_W, NODE_H));
        assert!(placed.x.is_finite() && placed.y.is_finite());
        assert!(placed.x >= 0.0 && placed.y >= 0.0);
        assert!(placed.x + placed.w <= layout.width);
        assert!(placed.y + placed.h <= layout.height);
        for other in &layout.placed[index + 1..] {
            assert!(
                placed.x + placed.w <= other.x
                    || other.x + other.w <= placed.x
                    || placed.y + placed.h <= other.y
                    || other.y + other.h <= placed.y
            );
        }
    }
}

#[test]
fn layout_layers_and_centers_rows_while_preserving_graph_order() {
    let graph = layout_graph();
    let placed = layout(&graph, 1000.0);
    assert_rectangles(&graph, &placed);
    assert_eq!(placed.width, 1000.0);
    assert_eq!(placed.height, 4.0 * NODE_H + 3.0 * GAP_Y);
    for (row, kind) in [
        ArchNodeKind::Coordinator,
        ArchNodeKind::Lane,
        ArchNodeKind::Agent,
        ArchNodeKind::Provider,
    ]
    .into_iter()
    .enumerate()
    {
        let nodes: Vec<_> = graph
            .nodes
            .iter()
            .zip(&placed.placed)
            .filter(|(node, _)| node.kind == kind)
            .map(|(_, placed)| placed)
            .collect();
        let width = nodes.len() as f32 * NODE_W + (nodes.len() - 1) as f32 * GAP_X;
        for (column, node) in nodes.iter().enumerate() {
            assert_eq!(node.y, row as f32 * (NODE_H + GAP_Y));
            assert_eq!(
                node.x,
                (1000.0 - width) / 2.0 + column as f32 * (NODE_W + GAP_X)
            );
        }
    }
    assert_eq!(placed, layout(&graph, 1000.0));
}

#[test]
fn narrow_layout_wraps_each_layer_into_centered_bands() {
    let graph = layout_graph();
    let width = 2.0 * NODE_W + GAP_X;
    let placed = layout(&graph, width);
    assert_rectangles(&graph, &placed);
    assert_eq!(placed.height, 6.0 * NODE_H + 5.0 * GAP_Y);
    // Two coordinators fit exactly, followed by one centered coordinator, then lanes.
    for (index, x, band) in [
        (2, 0.0, 0),
        (4, NODE_W + GAP_X, 0),
        (8, (width - NODE_W) / 2.0, 1),
        (3, 0.0, 2),
        (6, NODE_W + GAP_X, 2),
        (1, 0.0, 3),
        (5, NODE_W + GAP_X, 3),
        (7, 0.0, 4),
        (9, NODE_W + GAP_X, 4),
        (0, (width - NODE_W) / 2.0, 5),
    ] {
        assert_eq!(placed.placed[index].x, x);
        assert_eq!(placed.placed[index].y, band as f32 * (NODE_H + GAP_Y));
    }
    let narrower = layout(&graph, width - 1.0);
    assert_rectangles(&graph, &narrower);
    assert_eq!(
        narrower.height,
        graph.nodes.len() as f32 * (NODE_H + GAP_Y) - GAP_Y
    );
}

#[test]
fn layout_handles_tiny_and_nonfinite_widths_with_a_single_node_minimum() {
    let graph = layout_graph();
    for width in [
        0.0,
        -10.0,
        NODE_W - 1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let placed = layout(&graph, width);
        assert_rectangles(&graph, &placed);
        assert_eq!(placed.width, NODE_W);
        assert!(placed.placed.iter().all(|node| node.x == 0.0));
        assert_eq!(
            placed.height,
            graph.nodes.len() as f32 * (NODE_H + GAP_Y) - GAP_Y
        );
    }
}

#[test]
fn sample_layout_never_overlaps_and_is_deterministic_at_multiple_widths() {
    let graph = build_graph(
        &sample::projects().unwrap()[0],
        &sample::fleet().unwrap(),
        &sample::providers().unwrap(),
        &[],
    );
    for width in [1.0, 168.0, 360.0, 800.0, 1200.0, 4096.0] {
        let placed = layout(&graph, width);
        assert_rectangles(&graph, &placed);
        assert_eq!(placed, layout(&graph, width));
    }
}

#[test]
fn empty_layout_is_zero_size_and_missing_layers_take_no_space() {
    for width in [0.0, 1000.0, f32::NAN] {
        assert_eq!(layout(&ArchGraph::default(), width), ArchLayout::default());
    }
    let mut graph = layout_graph();
    graph
        .nodes
        .retain(|node| node.kind == ArchNodeKind::Provider);
    let placed = layout(&graph, 800.0);
    assert_rectangles(&graph, &placed);
    assert_eq!(placed.placed[0].y, 0.0);
    assert_eq!(placed.height, NODE_H);
}
