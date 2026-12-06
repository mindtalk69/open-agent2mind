pub mod fleet;
pub mod live;
pub mod plans;

use gpui_kit::base::TestSupportExt;
use gpui_kit::component::{
    ActiveTheme, Collapsible, TitleBar, h_flex,
    sidebar::{Sidebar, SidebarItem, SidebarMenuItem},
    status_bar::StatusBar,
    v_flex,
};
use gpui_kit::{prelude::*, *};

use crate::sample;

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
    Live,
    Fleet,
    Plans,
}

// Sidebar supplies positional IDs; retain meaningful IDs when its items are rearranged.
#[derive(Clone)]
struct NavigationItem {
    id: &'static str,
    item: SidebarMenuItem,
}

impl Collapsible for NavigationItem {
    fn is_collapsed(&self) -> bool {
        false
    }

    fn collapsed(self, _: bool) -> Self {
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
    selected: View,
    live: Entity<live::LiveView>,
    fleet: Entity<fleet::FleetView>,
    plans: Entity<plans::PlansView>,
    seq: u64,
    task_count: usize,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = sample::live().expect("embedded live fixtures must parse");
        let seq = store.seq();
        let task_count = a2m_model::live_rows(&store).len();
        Self {
            selected: View::Live,
            live: cx.new(|cx| live::LiveView::new(&store, window, cx)),
            fleet: cx.new(|cx| fleet::FleetView::new(window, cx)),
            plans: cx.new(|_| plans::PlansView::new()),
            seq,
            task_count,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let navigation = [
            (View::Live, "nav-live", "Live runs"),
            (View::Fleet, "nav-fleet", "Fleet"),
            (View::Plans, "nav-plans", "Plans"),
        ]
        .map(|(view, id, label)| NavigationItem {
            id,
            item: SidebarMenuItem::new(label)
                .active(self.selected == view)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = view;
                    cx.notify();
                })),
        });
        let content = match self.selected {
            View::Live => self.live.clone().into_any_element(),
            View::Fleet => self.fleet.clone().into_any_element(),
            View::Plans => self.plans.clone().into_any_element(),
        };

        v_flex()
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
                            .w(px(200.))
                            .collapsible(false)
                            .header("Workspace")
                            .children(navigation),
                    )
                    .child(div().flex_1().min_w_0().h_full().child(content)),
            )
            .child(
                StatusBar::new()
                    .left(
                        div()
                            .id("connection-status")
                            .test_support()
                            .role(Role::Status)
                            .aria_label("Sample data · offline")
                            .child("Sample data · offline"),
                    )
                    .right(format!("seq {} · {} task(s)", self.seq, self.task_count)),
            )
    }
}
