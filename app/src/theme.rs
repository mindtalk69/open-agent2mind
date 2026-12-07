//! The dark product palette from the desktop design of 2026-12-06.
//! Every spec role maps directly to the identically named gpui-kit 0.12 field.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{px, rgb, App, Global, Hsla, Pixels};

/// Running now: reserved for live work, independently of semantic status colors.
pub struct LiveColor(pub Hsla);

impl Global for LiveColor {}

/// Product tokens that gpui-kit's theme cannot represent.
#[allow(dead_code, reason = "Tokens for the subsequent redesigned views.")]
pub trait AppThemeExt {
    fn live(&self) -> Hsla;

    /// gpui-kit derives native sm as md / 2 (3.5); chips use this product token.
    fn radius_sm(&self) -> Pixels;
}

impl AppThemeExt for App {
    fn live(&self) -> Hsla {
        self.global::<LiveColor>().0
    }

    fn radius_sm(&self) -> Pixels {
        px(5.)
    }
}

/// Install after kit initialization and before opening any windows.
pub fn apply(cx: &mut App) {
    // Mode changes load the registered palette: finish that before our edits.
    Theme::update(cx, |theme| theme.mode = ThemeMode::Dark);
    Theme::update(cx, |theme| {
        let c = &mut theme.colors;
        c.background = rgb(0x0D1220).into();
        c.foreground = rgb(0xE7EAF3).into();
        c.sidebar = rgb(0x0A0E19).into();
        c.group_box = rgb(0x121829).into();
        c.popover = rgb(0x121829).into();
        c.muted = rgb(0x182035).into();
        c.muted_foreground = rgb(0x8F99B0).into();
        c.border = rgb(0x222B40).into();
        c.input = rgb(0x2E3954).into();
        c.list_active = rgb(0x1A2240).into();
        c.primary = rgb(0x8B9BFF).into();
        c.primary_foreground = rgb(0x0D1220).into();
        c.success = rgb(0x4CC38A).into();
        c.warning = rgb(0xE8AA4A).into();
        c.danger = rgb(0xF2706F).into();
        c.info = rgb(0x8B9BFF).into();

        // Related surfaces reuse their named spec role without color changes.
        c.group_box_foreground = c.foreground;
        c.popover_foreground = c.foreground;
        c.sidebar_foreground = c.foreground;
        c.sidebar_accent = c.list_active;
        c.sidebar_accent_foreground = c.foreground;
        c.sidebar_primary = c.primary;
        c.sidebar_primary_foreground = c.primary_foreground;
        c.sidebar_border = c.border;
        c.title_bar = c.sidebar;
        c.title_bar_border = c.border;
        c.status_bar = c.sidebar;
        c.status_bar_border = c.border;
        c.window_border = c.border;
        c.accordion = c.group_box;
        c.description_list_label = c.group_box;
        c.description_list_label_foreground = c.muted_foreground;
        c.list = c.background;
        c.list_even = c.background;
        c.list_head = c.group_box;
        c.list_hover = c.muted;
        c.list_active_border = c.list_active;
        c.list_highlight_foreground = c.primary;
        c.table = c.background;
        c.table_even = c.background;
        c.table_head = c.group_box;
        c.table_head_foreground = c.foreground;
        c.table_foot = c.group_box;
        c.table_foot_foreground = c.foreground;
        c.table_hover = c.muted;
        c.table_active = c.list_active;
        c.table_active_border = c.list_active;
        c.table_row_border = c.border;
        c.accent = c.muted;
        c.accent_foreground = c.foreground;
        c.secondary = c.muted;
        c.secondary_foreground = c.foreground;
        c.button = c.muted;
        c.button_foreground = c.foreground;
        c.tab = c.background;
        c.tab_bar = c.sidebar;
        c.tab_bar_segmented = c.muted;
        c.tab_foreground = c.muted_foreground;
        c.tab_active = c.list_active;
        c.tab_active_foreground = c.foreground;
        c.skeleton = c.muted;
        c.scrollbar = c.background;
        c.scrollbar_thumb = c.border;
        c.scrollbar_thumb_hover = c.input;
        c.ring = c.primary;
        c.caret = c.primary;
        c.drag_border = c.primary;
        c.link = c.primary;
        c.progress_bar = c.primary;
        c.slider_bar = c.primary;
        c.slider_thumb = c.primary;
        c.switch = c.muted;
        c.switch_thumb = c.foreground;

        // Selection and drop targets are the spec primary at 25% opacity.
        c.selection = c.primary.alpha(0.25);
        c.drop_target = c.selection;
        // Hover/pressed colors change only HSL lightness by +4/-4 points.
        for (color, hover, active) in [
            (c.primary, &mut c.primary_hover, &mut c.primary_active),
            (c.secondary, &mut c.secondary_hover, &mut c.secondary_active),
            (c.danger, &mut c.danger_hover, &mut c.danger_active),
            (c.success, &mut c.success_hover, &mut c.success_active),
            (c.warning, &mut c.warning_hover, &mut c.warning_active),
            (c.info, &mut c.info_hover, &mut c.info_active),
        ] {
            *hover = Hsla {
                l: (color.l + 0.04).min(1.),
                ..color
            };
            *active = Hsla {
                l: (color.l - 0.04).max(0.),
                ..color
            };
        }
        // Status foregrounds reuse the dark work-area color for contrast.
        c.danger_foreground = c.background;
        c.success_foreground = c.background;
        c.warning_foreground = c.background;
        c.info_foreground = c.background;
        c.button_hover = c.secondary_hover;
        c.button_active = c.secondary_active;
        c.link_hover = c.primary_hover;
        c.link_active = c.primary_active;

        // Button-specific overrides must follow their semantic roles too.
        c.button_primary = c.primary;
        c.button_primary_foreground = c.primary_foreground;
        c.button_primary_hover = c.primary_hover;
        c.button_primary_active = c.primary_active;
        c.button_secondary = c.secondary;
        c.button_secondary_foreground = c.secondary_foreground;
        c.button_secondary_hover = c.secondary_hover;
        c.button_secondary_active = c.secondary_active;
        c.button_success = c.success;
        c.button_success_foreground = c.success_foreground;
        c.button_success_hover = c.success_hover;
        c.button_success_active = c.success_active;
        c.button_warning = c.warning;
        c.button_warning_foreground = c.warning_foreground;
        c.button_warning_hover = c.warning_hover;
        c.button_warning_active = c.warning_active;
        c.button_danger = c.danger;
        c.button_danger_foreground = c.danger_foreground;
        c.button_danger_hover = c.danger_hover;
        c.button_danger_active = c.danger_active;
        c.button_info = c.info;
        c.button_info_foreground = c.info_foreground;
        c.button_info_hover = c.info_hover;
        c.button_info_active = c.info_active;

        theme.radius = px(7.);
        theme.radius_lg = px(10.);
        // No fallback-list field in 0.12: GPUI owns missing-font fallback.
        theme.font_family = "Segoe UI Variable".into();
        // Root uses this as its rem base, scaling type and geometry together.
        theme.font_size = px(13.);
        // Keep the default mono face. Small table rows (~32 px) are per table.
    });
    cx.set_global(LiveColor(rgb(0x43D2C6).into()));
}
