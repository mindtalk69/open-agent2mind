#![forbid(unsafe_code)]

// Unused until `AppState::connect` is wired (plan oa2m-live, L1).
#[allow(dead_code)]
mod config;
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
                let state = cx.new(state::AppState::sample);
                cx.new(|cx| views::Shell::new(state, window, cx))
            })
            .expect("open open-agent2mind window");
            cx.activate(true);
        });
}
