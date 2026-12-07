#[path = "../src/sample.rs"]
mod sample;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/theme.rs"]
mod theme;
#[path = "../src/views/mod.rs"]
mod views;

use gpui_kit::component::{ActiveTheme, Theme, ThemeMode};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Hsla, TestAppContext, px, rgb};
use theme::AppThemeExt;

#[gpui_kit::test]
fn installs_the_design_palette(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
        let theme = cx.theme();
        for (role, actual, expected) in [
            ("background", theme.background, 0x0D1220),
            ("foreground", theme.foreground, 0xE7EAF3),
            ("sidebar", theme.sidebar, 0x0A0E19),
            ("group_box", theme.group_box, 0x121829),
            ("popover", theme.popover, 0x121829),
            ("muted", theme.muted, 0x182035),
            ("muted_foreground", theme.muted_foreground, 0x8F99B0),
            ("border", theme.border, 0x222B40),
            ("input", theme.input, 0x2E3954),
            ("list_active", theme.list_active, 0x1A2240),
            ("primary", theme.primary, 0x8B9BFF),
            ("primary_foreground", theme.primary_foreground, 0x0D1220),
            ("success", theme.success, 0x4CC38A),
            ("warning", theme.warning, 0xE8AA4A),
            ("danger", theme.danger, 0xF2706F),
            ("info", theme.info, 0x8B9BFF),
        ] {
            assert_eq!(actual, rgb(expected).into(), "{role}");
        }
        assert_eq!(cx.live(), rgb(0x43D2C6).into());
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert_eq!(cx.radius_sm(), px(5.));
        assert_eq!(theme.radius, px(7.));
        assert_eq!(theme.radius_lg, px(10.));
        assert_eq!(theme.radius_tokens().md, px(7.));
        assert_eq!(theme.radius_tokens().lg, px(10.));
        assert_eq!(theme.font_family, "Segoe UI Variable");
        assert_eq!(theme.font_size, px(13.));
        assert_eq!(theme.semantic_tokens().typography.md.size, px(13.));
    });
}

#[gpui_kit::test]
fn keeps_component_and_base_tokens_in_step_from_either_mode(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            Theme::change(mode, None, cx);
            let mono = cx.theme().mono_font_family.clone();
            theme::apply(cx);
            let theme = cx.theme();
            assert_eq!(theme.mode, ThemeMode::Dark);
            assert_eq!(theme.mono_font_family, mono);
            assert_eq!(theme.tokens.background.color, rgb(0x0D1220).into());
            assert_eq!(theme.tokens.sidebar.color, rgb(0x0A0E19).into());
            assert_eq!(theme.tokens.table_active.color, rgb(0x1A2240).into());
            assert_eq!(theme.tokens.button_primary.color, rgb(0x8B9BFF).into());
            assert_eq!(theme.ring, rgb(0x8B9BFF).into());
            let primary: Hsla = rgb(0x8B9BFF).into();
            assert_eq!(theme.selection, primary.alpha(0.25));
            assert_eq!(theme.primary_hover.h, primary.h);
            assert_eq!(theme.primary_hover.s, primary.s);
            assert_eq!(theme.primary_hover.l, primary.l + 0.04);
            assert_eq!(theme.primary_active.l, primary.l - 0.04);
            assert_eq!(
                gpui_kit::base::Theme::global(cx).tokens,
                theme.semantic_tokens()
            );
        }
    });
}

#[gpui_kit::test]
fn shell_uses_the_product_rem_base(cx: &mut TestAppContext) {
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
        views::bind_keys(cx);
        gpui_kit::open_window(views::window_options(cx), cx, |window, cx| {
            let state = cx.new(state::AppState::sample);
            cx.new(|cx| views::Shell::new(state, window, cx))
        })
        .expect("open themed shell")
        .0
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.rem_size(), px(13.));
        assert!(window.find("view-dashboard").visible());
        for (nav, destination) in [
            ("nav-runs", "view-runs"),
            ("nav-fleet", "view-fleet"),
            ("nav-plans", "view-plans"),
            ("nav-assessments", "view-assessments"),
            ("nav-coordination", "view-coordination"),
        ] {
            window.click(nav, cx);
            assert!(window.find(destination).visible());
        }
    })
    .expect("render and navigate the themed shell");
}
