use gpui_kit::base::{TestSupportExt, TestTextExt};
use gpui_kit::component::{
    ActiveTheme, IndexPath,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle},
    h_flex,
    list::{List, ListDelegate, ListEvent, ListItem, ListState},
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::state::{AppState, ConnectionStatus, CoordinationEntry, StateEvent};

fn format_notice_time(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let parse = || -> Option<String> {
        let prefix = iso.get(..16)?;
        if !prefix.bytes().enumerate().all(|(ix, byte)| match ix {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 => byte == b':',
            _ => byte.is_ascii_digit(),
        }) {
            return None;
        }
        let year: u32 = prefix[..4].parse().ok()?;
        let month: usize = prefix[5..7].parse().ok()?;
        let day: u32 = prefix[8..10].parse().ok()?;
        let hour: u32 = prefix[11..13].parse().ok()?;
        let minute: u32 = prefix[14..16].parse().ok()?;
        let month_name = MONTHS.get(month.checked_sub(1)?)?;
        let leap_year =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            2 if leap_year => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if year == 0 || !(1..=days).contains(&day) || hour > 23 || minute > 59 {
            return None;
        }
        // Only label UTC timestamps as UTC. Preserve other or malformed input verbatim.
        let suffix = iso.get(16..)?.strip_suffix('Z')?;
        if !suffix.is_empty() {
            let seconds = suffix.strip_prefix(':')?;
            let seconds = if let Some((seconds, fraction)) = seconds.split_once('.') {
                if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                    return None;
                }
                seconds
            } else {
                seconds
            };
            if seconds.len() != 2
                || !seconds.bytes().all(|byte| byte.is_ascii_digit())
                || seconds.parse::<u32>().ok()? > 59
            {
                return None;
            }
        }
        Some(format!("{month_name} {day} · {hour:02}:{minute:02} UTC"))
    };
    parse().unwrap_or_else(|| iso.to_owned())
}

struct CoordinationList {
    rows: Vec<CoordinationEntry>,
}

impl CoordinationList {
    fn rows(state: &AppState) -> Vec<CoordinationEntry> {
        let mut rows = state.coordination().to_vec();
        // The offline feed supplies ISO timestamps in UTC.
        rows.sort_by(|left, right| right.at.cmp(&left.at));
        rows
    }
}

impl ListDelegate for CoordinationList {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let entry = self.rows.get(ix.row)?;
        let time = format_notice_time(&entry.at);
        Some(
            ListItem::new(SharedString::from(entry.id.clone()))
                .accessibility_label(format!("{} · {}", entry.at, entry.summary))
                .py_3()
                .when(ix.row + 1 < self.rows.len(), |row| {
                    row.border_b_1().border_color(cx.theme().border)
                })
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .w(rems(12.))
                                .flex_shrink_0()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(time.clone())
                                .test_text(time),
                        )
                        .child(
                            div()
                                .text_sm()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(entry.summary.clone())
                                .test_text(entry.summary.clone()),
                        ),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        // ListState owns the positional cursor; the view retains the domain id.
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        let title = "No coordination events";
        let description = "Handoffs between Claude, Hermes and JEV appear here.";
        Empty::new().header(
            EmptyHeader::new()
                .title(EmptyTitle::new().child(title.test_text(title)))
                .description(EmptyDescription::new().child(description.test_text(description))),
        )
    }
}

pub struct CoordinationView {
    state: Entity<AppState>,
    list: Entity<ListState<CoordinationList>>,
    selected_id: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

impl CoordinationView {
    pub fn new(state: &Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rows = CoordinationList::rows(state.read(cx));
        let list = cx.new(|cx| ListState::new(CoordinationList { rows }, window, cx));
        let selection_subscription = cx.subscribe(&list, |this, list, _: &ListEvent, cx| {
            let list = list.read(cx);
            this.selected_id = list
                .selected_index()
                .and_then(|ix| list.delegate().rows.get(ix.row))
                .map(|entry| entry.id.clone().into());
            cx.notify();
        });
        let state_subscription =
            cx.subscribe_in(state, window, |this, _, _: &StateEvent, window, cx| {
                let rows = CoordinationList::rows(this.state.read(cx));
                let selected = this.selected_id.as_ref().and_then(|id| {
                    rows.iter()
                        .position(|entry| entry.id == id.as_ref())
                        .map(IndexPath::new)
                });
                if selected.is_none() {
                    this.selected_id = None;
                }
                this.list.update(cx, |list, cx| {
                    list.delegate_mut().rows = rows;
                    list.set_selected_index(selected, window, cx);
                    cx.notify();
                });
                cx.notify();
            });
        Self {
            state: state.clone(),
            list,
            selected_id: None,
            _subscriptions: [selection_subscription, state_subscription],
        }
    }
}

impl Render for CoordinationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("view-coordination")
            .test_support()
            .size_full()
            .min_h_0()
            .min_w_0()
            .when(
                self.state.read(cx).status() == ConnectionStatus::Offline,
                |view| {
                    view.child(
                        div()
                            .px_4()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Offline · Showing last available data")
                            .test_text("Offline · Showing last available data"),
                    )
                },
            )
            .child(
                div()
                    .id("coordination-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(List::new(&self.list).px_4().py_2()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::format_notice_time;

    #[test]
    fn formats_utc_notice_time() {
        assert_eq!(
            format_notice_time("2026-12-06T10:00:00Z"),
            "Dec 6 · 10:00 UTC"
        );
        assert_eq!(format_notice_time("2026-12-06T10:00Z"), "Dec 6 · 10:00 UTC");
    }

    #[test]
    fn formats_other_months_and_fractional_seconds() {
        assert_eq!(
            format_notice_time("2026-01-09T03:07:12.500Z"),
            "Jan 9 · 03:07 UTC"
        );
        assert_eq!(
            format_notice_time("2024-02-29T23:59:59Z"),
            "Feb 29 · 23:59 UTC"
        );
    }

    #[test]
    fn preserves_unparseable_notice_time() {
        for input in [
            "",
            "not a timestamp",
            "2026-12",
            "２０２６-12-06T10:00:00Z",
            "2026-00-06T10:00:00Z",
            "2026-13-06T10:00:00Z",
            "2026-02-29T10:00:00Z",
            "2026-04-31T10:00:00Z",
            "2026-12-00T10:00:00Z",
            "2026-12-06T24:00:00Z",
            "2026-12-06T10:60:00Z",
            "2026-12-06T10:00:60Z",
            "2026-12-06T10:00:00.Z",
            "2026-12-06T10:00:00+07:00",
            "2026-12-06T10:00:00Zjunk",
        ] {
            assert_eq!(format_notice_time(input), input);
        }
    }
}
