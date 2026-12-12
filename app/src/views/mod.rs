pub mod architecture;
pub mod assessments;
pub mod coordination;
pub mod dashboard;
pub mod fleet;
pub mod geo;
pub mod live;
pub mod plans;
pub mod projects;
pub mod providers;
pub mod settings;
pub mod tooling;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{
    ActiveTheme, Collapsible, Icon, IconName, Sizable, TitleBar,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputState},
    kbd::Kbd,
    sidebar::{Sidebar, SidebarGroup, SidebarItem, SidebarMenuItem, SidebarToggleButton},
    spinner::Spinner,
    status_bar::StatusBar,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, StateEvent};

actions!(
    shell,
    [
        ShowDashboard,
        ShowFleet,
        ShowProviders,
        ShowProjects,
        ShowTooling,
        ShowArchitecture,
        ShowRuns,
        ShowPlans,
        ShowAssessments,
        ShowCoordination,
        ShowSettings
    ]
);

pub fn bind_keys(cx: &mut App) {
    let keys = if cfg!(target_os = "macos") {
        [
            "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
            "cmd-0", "cmd-,",
        ]
    } else {
        [
            "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8",
            "ctrl-9", "ctrl-0", "ctrl-,",
        ]
    };
    cx.bind_keys([
        KeyBinding::new(keys[0], ShowDashboard, Some("Shell")),
        KeyBinding::new(keys[1], ShowFleet, Some("Shell")),
        KeyBinding::new(keys[2], ShowProviders, Some("Shell")),
        KeyBinding::new(keys[3], ShowProjects, Some("Shell")),
        KeyBinding::new(keys[4], ShowTooling, Some("Shell")),
        KeyBinding::new(keys[5], ShowArchitecture, Some("Shell")),
        KeyBinding::new(keys[6], ShowRuns, Some("Shell")),
        KeyBinding::new(keys[7], ShowPlans, Some("Shell")),
        KeyBinding::new(keys[8], ShowAssessments, Some("Shell")),
        KeyBinding::new(keys[9], ShowCoordination, Some("Shell")),
        KeyBinding::new(keys[10], ShowSettings, Some("Shell")),
    ]);
}

pub fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(800.)),
            cx,
        ))),
        window_min_size: Some(size(px(800.), px(600.))),
        ..TitleBar::window_options()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Dashboard,
    Fleet,
    Providers,
    Projects,
    Tooling,
    Architecture,
    Geo,
    Runs,
    Plans,
    Assessments,
    Coordination,
    Settings,
}

// Sidebar supplies positional IDs; retain meaningful IDs when its items are rearranged.
#[derive(Clone)]
struct NavigationItem {
    id: &'static str,
    item: SidebarMenuItem,
}

impl Collapsible for NavigationItem {
    fn is_collapsed(&self) -> bool {
        self.item.is_collapsed()
    }

    fn collapsed(mut self, collapsed: bool) -> Self {
        self.item = self.item.collapsed(collapsed);
        self
    }
}

impl SidebarItem for NavigationItem {
    fn render(
        self,
        _: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        self.item.render(self.id, window, cx)
    }
}

// A sidebar can contain both unlabelled destinations and a labelled Work group.
#[derive(Clone)]
enum NavigationEntry {
    Item(Box<NavigationItem>),
    Work(SidebarGroup<NavigationItem>),
}

impl Collapsible for NavigationEntry {
    fn is_collapsed(&self) -> bool {
        match self {
            Self::Item(item) => item.is_collapsed(),
            Self::Work(group) => group.is_collapsed(),
        }
    }

    fn collapsed(self, collapsed: bool) -> Self {
        match self {
            Self::Item(item) => Self::Item(Box::new((*item).collapsed(collapsed))),
            Self::Work(group) => Self::Work(group.collapsed(collapsed)),
        }
    }
}

impl SidebarItem for NavigationEntry {
    fn render(
        self,
        _: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        match self {
            Self::Item(item) => {
                let id = item.id;
                (*item).render(id, window, cx).into_any_element()
            }
            Self::Work(group) => group.render("nav-work", window, cx).into_any_element(),
        }
    }
}

// This server label will come from configuration in a later step.
const SERVER_NAME: &str = "mlk-server";
const SEARCH_PLACEHOLDER: &str = "Search agents, projects and commands";
// 1100 logical pixels at the product's default 13-pixel rem; scales with text size.
const NARROW_WINDOW_WIDTH: Rems = rems(1100. / 13.);

pub struct Shell {
    state: Entity<AppState>,
    selected: View,
    focus: FocusHandle,
    sidebar_collapsed: bool,
    window_narrow: bool,
    search: Entity<InputState>,
    dashboard: Entity<dashboard::DashboardView>,
    providers: Entity<providers::ProvidersView>,
    architecture: Entity<architecture::ArchitectureView>,
    geo: Entity<geo::GeoView>,
    projects: Entity<projects::ProjectsView>,
    tooling: Entity<tooling::ToolingView>,
    settings: Entity<settings::SettingsView>,
    live: Entity<live::LiveView>,
    fleet: Entity<fleet::FleetView>,
    plans: Entity<plans::PlansView>,
    assessments: Entity<assessments::AssessmentsView>,
    coordination: Entity<coordination::CoordinationView>,
    _subscription: Subscription,
    _bounds_subscription: Subscription,
    _status_clock: Task<()>,
}

impl Shell {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let subscription = cx.subscribe(&state, |_, _, _: &StateEvent, cx| cx.notify());
        let window_narrow =
            window.viewport_size().width < NARROW_WINDOW_WIDTH.to_pixels(cx.theme().font_size);
        let bounds_subscription = cx.observe_window_bounds(window, |this, window, cx| {
            let narrow =
                window.viewport_size().width < NARROW_WINDOW_WIDTH.to_pixels(window.rem_size());
            // A manual choice lasts until the next crossing, including height-only resizes.
            if narrow != this.window_narrow {
                this.window_narrow = narrow;
                this.sidebar_collapsed = narrow;
                cx.notify();
            }
        });
        let status_clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this
                    .update(cx, |this, cx| {
                        if this.state.read(cx).last_sync_at().is_some() {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            selected: View::Dashboard,
            focus,
            sidebar_collapsed: window_narrow,
            window_narrow,
            search: cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_PLACEHOLDER)),
            dashboard: cx.new(|cx| dashboard::DashboardView::new(&state, window, cx)),
            providers: cx.new(|cx| providers::ProvidersView::new(&state, window, cx)),
            architecture: cx.new(|cx| architecture::ArchitectureView::new(&state, window, cx)),
            geo: cx.new(|cx| {
                geo::GeoView::new(crate::geo_model::feed_path_from_env(), window, cx)
            }),
            projects: cx.new(|cx| projects::ProjectsView::new(&state, window, cx)),
            tooling: cx.new(|cx| tooling::ToolingView::new(&state, window, cx)),
            settings: cx.new(|cx| settings::SettingsView::new(&state, window, cx)),
            live: cx.new(|cx| live::LiveView::new(&state, window, cx)),
            fleet: cx.new(|cx| fleet::FleetView::new(&state, window, cx)),
            plans: cx.new(|cx| plans::PlansView::new(&state, window, cx)),
            assessments: cx.new(|cx| assessments::AssessmentsView::new(&state, window, cx)),
            coordination: cx.new(|cx| coordination::CoordinationView::new(&state, window, cx)),
            state,
            _subscription: subscription,
            _bounds_subscription: bounds_subscription,
            _status_clock: status_clock,
        }
    }

    fn select(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = view;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn navigation_item(
        &self,
        view: View,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        cx: &Context<Self>,
    ) -> NavigationItem {
        let state = self.state.read(cx);
        let count = match view {
            View::Fleet => Some(state.fleet().len()),
            View::Providers => Some(state.providers().len()),
            View::Projects => Some(state.projects().len()),
            _ => None,
        };
        NavigationItem {
            id,
            item: SidebarMenuItem::new(label)
                .icon(icon)
                .active(self.selected == view)
                .when_some(count, |item, count| {
                    item.suffix(move |_, cx| {
                        div()
                            .id(SharedString::from(format!("{id}-count")))
                            .test_support()
                            .aria_label(count.to_string())
                            .text_sm()
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .child(count.to_string())
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select(view, window, cx);
                })),
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = [
            (
                View::Dashboard,
                "nav-dashboard",
                "Dashboard",
                IconName::LayoutDashboard,
            ),
            (View::Fleet, "nav-fleet", "Fleet", IconName::Bot),
            (
                View::Providers,
                "nav-providers",
                "Providers",
                IconName::Globe,
            ),
            (View::Projects, "nav-projects", "Projects", IconName::Folder),
            (View::Tooling, "nav-tooling", "Tooling", IconName::Settings2),
            (
                View::Architecture,
                "nav-architecture",
                "Architecture",
                IconName::Network,
            ),
            (View::Geo, "nav-geo", "Geo map", IconName::Map),
        ]
        .map(|(view, id, label, icon)| {
            NavigationEntry::Item(Box::new(self.navigation_item(view, id, label, icon, cx)))
        });
        let work = [
            (View::Runs, "nav-runs", "Runs", IconName::SquareTerminal),
            (View::Plans, "nav-plans", "Plans", IconName::FileText),
            (
                View::Assessments,
                "nav-assessments",
                "Assessments",
                IconName::CircleCheck,
            ),
            (
                View::Coordination,
                "nav-coordination",
                "Coordination",
                IconName::Network,
            ),
        ]
        .map(|(view, id, label, icon)| self.navigation_item(view, id, label, icon, cx));
        let settings = self
            .navigation_item(
                View::Settings,
                "nav-settings",
                "Settings",
                IconName::Settings,
                cx,
            )
            .collapsed(self.sidebar_collapsed)
            .render("nav-settings", window, cx)
            .into_any_element();
        let content = match self.selected {
            View::Dashboard => self.dashboard.clone().into_any_element(),
            View::Providers => self.providers.clone().into_any_element(),
            View::Projects => self.projects.clone().into_any_element(),
            View::Tooling => self.tooling.clone().into_any_element(),
            View::Architecture => self.architecture.clone().into_any_element(),
            View::Geo => self.geo.clone().into_any_element(),
            View::Settings => self.settings.clone().into_any_element(),
            View::Runs => div()
                .id("view-runs")
                .test_support()
                .size_full()
                .child(self.live.clone())
                .into_any_element(),
            View::Fleet => self.fleet.clone().into_any_element(),
            View::Plans => self.plans.clone().into_any_element(),
            View::Assessments => self.assessments.clone().into_any_element(),
            View::Coordination => self.coordination.clone().into_any_element(),
        };
        let state = self.state.read(cx);
        let drift_count = state
            .fleet()
            .iter()
            .filter(|row| fleet::is_drift(row))
            .count();
        let (status, icon) = connection_label(state.status());
        // CoordinationEntry currently exposes id, at and summary, but no state.
        // Keep absence explicit; summaries are not evidence of a coordinator state.
        let _latest_coordination = state.coordination().iter().max_by_key(|entry| &entry.at);
        let coordinators = [
            ("coordinator-claude", "Claude"),
            ("coordinator-hermes", "Hermes"),
            ("coordinator-jev", "JEV"),
        ]
        .map(|(id, name)| {
            h_flex()
                .id(id)
                .test_support()
                .aria_label(format!("{name}: No data"))
                .justify_between()
                .gap_2()
                .text_sm()
                .child(name)
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child("No data"),
                )
        });
        let count = state.runs().len();
        let run_count = format!("{count} {}", if count == 1 { "run" } else { "runs" });
        let sequence = format!("seq {}", state.seq());
        let updated = state
            .last_sync_at()
            .and_then(|at| seconds_since_sync(at, SystemTime::now()))
            .map(|seconds| format!("updated {}", format_age(seconds)));

        v_flex()
            .track_focus(&self.focus)
            .key_context("Shell")
            .on_action(cx.listener(|this, _: &ShowDashboard, window, cx| {
                this.select(View::Dashboard, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowProviders, window, cx| {
                this.select(View::Providers, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowProjects, window, cx| {
                this.select(View::Projects, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowTooling, window, cx| {
                this.select(View::Tooling, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowArchitecture, window, cx| {
                this.select(View::Architecture, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowSettings, window, cx| {
                this.select(View::Settings, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ShowRuns, window, cx| this.select(View::Runs, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowFleet, window, cx| this.select(View::Fleet, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowPlans, window, cx| this.select(View::Plans, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowAssessments, window, cx| {
                this.select(View::Assessments, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowCoordination, window, cx| {
                this.select(View::Coordination, window, cx)
            }))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                TitleBar::new().h(rems(2.5)).child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_4()
                        .child(
                            div()
                                .id("app-name")
                                .test_support()
                                .aria_label("agent2mind")
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("agent2mind"),
                        )
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(SERVER_NAME),
                        )
                        .child(
                            div()
                                .id("search-tooltip")
                                .flex_1()
                                .min_w_0()
                                .tooltip(|window, cx| {
                                    Tooltip::new("Not available in this version").build(window, cx)
                                })
                                .child(
                                    Input::new(&self.search)
                                        .id("shell-search")
                                        .small()
                                        .disabled(true)
                                        .prefix(Icon::new(IconName::Search))
                                        .suffix(Kbd::label("Ctrl K")),
                                ),
                        )
                        .when(drift_count > 0, |bar| {
                            bar.child(
                                Button::new("title-drift")
                                    .ghost()
                                    .small()
                                    .flex_shrink_0()
                                    .bg(cx.theme().warning.opacity(0.15))
                                    .text_color(cx.theme().warning)
                                    .label(format!("Drift on {drift_count} agents"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.select(View::Fleet, window, cx);
                                    })),
                            )
                        }),
                ),
            )
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(
                        Sidebar::new("navigation")
                            .w(rems(14.5))
                            .collapsible(true)
                            .collapsed(self.sidebar_collapsed)
                            .children(main.into_iter().chain([NavigationEntry::Work(
                                SidebarGroup::new("Work").children(work),
                            )]))
                            .footer(
                                v_flex()
                                    .w_full()
                                    .gap_2()
                                    .when(!self.sidebar_collapsed, |footer| {
                                        footer.child(
                                            v_flex()
                                                .gap_2()
                                                .pb_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child("Coordinators"),
                                                )
                                                .children(coordinators),
                                        )
                                    })
                                    .child(settings)
                                    .when(!self.sidebar_collapsed, |footer| {
                                        footer.child(
                                            v_flex()
                                                .id("connection-card")
                                                .test_support()
                                                .aria_label(format!("{SERVER_NAME}: {status}"))
                                                .p_3()
                                                .gap_1()
                                                .text_sm()
                                                .bg(cx.theme().muted)
                                                .rounded(cx.theme().radius_tokens().md)
                                                .child(SERVER_NAME)
                                                .child(
                                                    div()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(status.clone()),
                                                ),
                                        )
                                    })
                                    .child(
                                        SidebarToggleButton::new()
                                            .collapsed(self.sidebar_collapsed)
                                            .accessibility_label(if self.sidebar_collapsed {
                                                "Expand sidebar"
                                            } else {
                                                "Collapse sidebar"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.sidebar_collapsed = !this.sidebar_collapsed;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(div().flex_1().min_w_0().h_full().child(content)),
            )
            .child(
                StatusBar::new()
                    .left(
                        h_flex()
                            .id("connection-status")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(status.clone())
                            .gap_2()
                            .text_color(match state.status() {
                                ConnectionStatus::AuthFailed => cx.theme().danger,
                                ConnectionStatus::Stale => cx.theme().warning,
                                _ => cx.theme().foreground,
                            })
                            .child(Icon::new(icon))
                            .child(status),
                    )
                    .when(state.is_loading(), |bar| {
                        bar.left(
                            h_flex()
                                .id("data-loading")
                                .test_support()
                                .role(Role::Status)
                                .aria_label("Loading data")
                                .gap_2()
                                .text_color(cx.theme().muted_foreground)
                                .child(Spinner::new().small())
                                .child("Loading data…"),
                        )
                    })
                    .when_some(updated, |bar, updated| {
                        bar.left(
                            div()
                                .id("last-updated")
                                .test_support()
                                .aria_label(updated.clone())
                                .child(updated),
                        )
                    })
                    .right(
                        div()
                            .id("run-count")
                            .test_support()
                            .aria_label(run_count.clone())
                            .text_color(cx.theme().foreground)
                            .child(run_count),
                    )
                    .right(
                        div()
                            .id("sequence")
                            .test_support()
                            .aria_label(sequence.clone())
                            .text_color(cx.theme().muted_foreground)
                            .child(sequence),
                    )
                    .right(
                        div()
                            .id("app-version")
                            .test_support()
                            .aria_label(concat!("v", env!("CARGO_PKG_VERSION")))
                            .text_color(cx.theme().muted_foreground)
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    ),
            )
    }
}

fn connection_label(status: ConnectionStatus) -> (String, IconName) {
    match status {
        ConnectionStatus::Connecting => ("Connecting".into(), IconName::Loader),
        ConnectionStatus::Live => ("Live".into(), IconName::CircleCheck),
        ConnectionStatus::Reconnecting { attempt } => (
            format!("Reconnecting (attempt {attempt})"),
            IconName::RefreshCw,
        ),
        ConnectionStatus::Polling => ("Polling".into(), IconName::RefreshCw),
        ConnectionStatus::Offline => ("Offline".into(), IconName::CircleX),
        ConnectionStatus::AuthFailed => (
            "Couldn't connect. Check the address and token.".into(),
            IconName::CircleAlert,
        ),
        ConnectionStatus::Stale => ("Out of date".into(), IconName::TriangleAlert),
    }
}

fn format_age(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s ago"),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}

// The server sends UTC ISO timestamps. Parse the calendar date as well as the
// clock so ages remain correct across midnight and leap days, without a new dependency.
fn seconds_since_sync(timestamp: &str, now: SystemTime) -> Option<u64> {
    let (date, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
    let mut date = date.split('-');
    let year: u64 = date.next()?.parse().ok()?;
    let month: usize = date.next()?.parse().ok()?;
    let day: u64 = date.next()?.parse().ok()?;
    if date.next().is_some() || !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let leap = |year: u64| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let months = [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=months[month - 1]).contains(&day) {
        return None;
    }
    let mut time = time.split(':');
    let hour: u64 = time.next()?.parse().ok()?;
    let minute: u64 = time.next()?.parse().ok()?;
    let seconds = time.next()?;
    let (seconds, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let second: u64 = seconds.parse().ok()?;
    if time.next().is_some()
        || hour >= 24
        || minute >= 60
        || second >= 60
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let days = (1970..year)
        .map(|y| if leap(y) { 366 } else { 365 })
        .sum::<u64>()
        + months[..month - 1].iter().sum::<u64>()
        + day
        - 1;
    let synced = days * 86400 + hour * 3600 + minute * 60 + second;
    Some(
        now.duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs()
            .saturating_sub(synced),
    )
}

#[cfg(test)]
mod tests {
    use super::{ConnectionStatus, connection_label, format_age, seconds_since_sync};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn connection_states_have_explicit_labels() {
        for (status, label) in [
            (ConnectionStatus::Connecting, "Connecting"),
            (ConnectionStatus::Live, "Live"),
            (
                ConnectionStatus::Reconnecting { attempt: 2 },
                "Reconnecting (attempt 2)",
            ),
            (ConnectionStatus::Polling, "Polling"),
            (ConnectionStatus::Offline, "Offline"),
            (
                ConnectionStatus::AuthFailed,
                "Couldn't connect. Check the address and token.",
            ),
            (ConnectionStatus::Stale, "Out of date"),
        ] {
            assert_eq!(connection_label(status).0, label);
        }
    }

    #[test]
    fn sync_age_uses_compact_units_at_boundaries() {
        for (seconds, expected) in [
            (0, "0 s ago"),
            (59, "59 s ago"),
            (60, "1 min ago"),
            (3599, "59 min ago"),
            (3600, "1 h ago"),
            (86399, "23 h ago"),
            (86400, "1 d ago"),
        ] {
            assert_eq!(format_age(seconds), expected, "{seconds} seconds");
        }
    }

    #[test]
    fn sync_age_handles_calendar_boundaries_and_bad_timestamps() {
        let now = UNIX_EPOCH + Duration::from_secs(1_709_251_203); // 2024-03-01T00:00:03Z
        assert_eq!(seconds_since_sync("2024-02-29T23:59:59.000Z", now), Some(4));
        assert_eq!(
            seconds_since_sync("2023-03-01T00:00:03Z", now),
            Some(366 * 86400)
        );
        assert_eq!(seconds_since_sync("2024-03-01T00:00:04Z", now), Some(0));
        for timestamp in [
            "",
            "invalid",
            "2023-02-29T00:00:00Z",
            "2024-01-01T24:00:00Z",
            "2024-01-01T00:00:00.badZ",
        ] {
            assert_eq!(seconds_since_sync(timestamp, now), None);
        }
    }
}
