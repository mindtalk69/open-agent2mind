#![forbid(unsafe_code)]

mod sample;
mod state;
mod views;

use gpui_kit::AppContext;

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            window.set_window_title("open-agent2mind");
            cx.new(|cx| views::Shell::new(window, cx))
        })
        .expect("open open-agent2mind window");
        cx.activate(true);
    });
}
