pub mod assessments;
pub mod coordination;
pub mod fleet;
pub mod live;
pub mod plans;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{
    ActiveTheme, Collapsible, Icon, IconName, TitleBar, h_flex,
    sidebar::{Sidebar, SidebarItem, SidebarMenuItem, SidebarToggleButton},
    status_bar::StatusBar,
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::{
    sample,
    state::{AppState, ConnectionStatus, StateEvent},
};

actions!(
    shell,
    [
        ShowRuns,
        ShowFleet,
        ShowPlans,
        ShowAssessments,
        ShowCoordination
    ]
);

pub fn bind_keys(cx: &mut App) {
    let keys = if cfg!(target_os = "macos") {
        ["cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5"]
    } else {
        ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5"]
    };
    cx.bind_keys([
        KeyBinding::new(keys[0], ShowRuns, Some("Shell")),
        KeyBinding::new(keys[1], ShowFleet, Some("Shell")),
        KeyBinding::new(keys[2], ShowPlans, Some("Shell")),
        KeyBinding::new(keys[3], ShowAssessments, Some("Shell")),
        KeyBinding::new(keys[4], ShowCoordination, Some("Shell")),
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
    Runs,
    Fleet,
    Plans,
    Assessments,
    Coordination,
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

pub struct Shell {
    state: Entity<AppState>,
    selected: View,
    focus: FocusHandle,
    sidebar_collapsed: bool,
    live: Entity<live::LiveView>,
    fleet: Entity<fleet::FleetView>,
    plans: Entity<plans::PlansView>,
    assessments: Entity<assessments::AssessmentsView>,
    coordination: Entity<coordination::CoordinationView>,
    _subscription: Subscription,
    _status_clock: Task<()>,
}

impl Shell {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = sample::live().expect("embedded live fixtures must parse");
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let subscription = cx.subscribe(&state, |_, _, _: &StateEvent, cx| cx.notify());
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
            selected: View::Runs,
            focus,
            sidebar_collapsed: false,
            live: cx.new(|cx| {
                drop(store);
                live::LiveView::new(&state, window, cx)
            }),
            fleet: cx.new(|cx| fleet::FleetView::new(window, cx)),
            plans: cx.new(|cx| plans::PlansView::new(&state, window, cx)),
            assessments: cx.new(|cx| assessments::AssessmentsView::new(&state, window, cx)),
            coordination: cx.new(|cx| coordination::CoordinationView::new(&state, window, cx)),
            state,
            _subscription: subscription,
            _status_clock: status_clock,
        }
    }

    fn select(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = view;
        self.focus.focus(window, cx);
        cx.notify();
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let navigation = [
            (View::Runs, "nav-runs", "Runs", IconName::SquareTerminal),
            (View::Fleet, "nav-fleet", "Fleet", IconName::Bot),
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
        .map(|(view, id, label, icon)| NavigationItem {
            id,
            item: SidebarMenuItem::new(label)
                .icon(icon)
                .active(self.selected == view)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select(view, window, cx);
                })),
        });
        let content = match self.selected {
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
        let (status, icon) = connection_label(state.status());
        let count = state.runs().len();
        let run_count = format!("{count} {}", if count == 1 { "run" } else { "runs" });
        let sequence = format!("seq {}", state.seq());
        let updated = state
            .last_sync_at()
            .and_then(|at| seconds_since_sync(at, SystemTime::now()))
            .map(|seconds| format!("updated {seconds} s ago"));

        v_flex()
            .track_focus(&self.focus)
            .key_context("Shell")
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
            .child(TitleBar::new().child("open-agent2mind"))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        Sidebar::new("navigation")
                            .w_56()
                            .collapsible(true)
                            .collapsed(self.sidebar_collapsed)
                            .footer(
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
                            )
                            .children(navigation),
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
    use super::{ConnectionStatus, connection_label, seconds_since_sync};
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
