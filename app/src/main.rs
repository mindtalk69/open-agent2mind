#![forbid(unsafe_code)]

mod arch_fx;
mod arch_layout;
mod arch_model;
// The test builds compile the view's own `arch_motion` copy (the standalone view test crates
// have no crate root model modules), so the bin's copy would be dead there.
#[cfg(not(test))]
mod arch_motion;
mod config;
mod geo_model;
mod geo_motion;
mod sample;
mod state;
mod theme;
mod views;

use gpui_kit::AppContext;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            theme::apply(cx);
            views::bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
                window.set_window_title("open-agent2mind");
                let state = cx.new(|cx| {
                    if std::env::args().any(|arg| arg == "--sample") {
                        state::AppState::sample(cx)
                    } else {
                        let mut state = state::AppState::disconnected(String::new(), cx);
                        state.connect(config::from_env(), cx);
                        state
                    }
                });
                cx.new(|cx| views::Shell::new(state, window, cx))
            })
            .expect("open open-agent2mind window");
            cx.activate(true);
        });
}
