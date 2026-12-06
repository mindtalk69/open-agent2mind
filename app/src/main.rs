#![forbid(unsafe_code)]

mod model;
mod sample;
mod state;
mod views;

use gpui_kit::AppContext;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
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
