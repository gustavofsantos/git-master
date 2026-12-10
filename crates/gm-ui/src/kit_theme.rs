//! Paints GPUI Kit's components with `GitMaster`'s palette (`theme.rs`) and fonts,
//! so a kit input, menu or dialog reads as the rest of the window. `theme.rs`
//! stays the one source of colour values; this only maps its roles onto the
//! kit's.

use gpui::component::theme::{Theme, ThemeMode};
use gpui::{App, px};

use crate::theme;

/// The kit's theme for the current mode of `theme.rs`. Call at startup and
/// whenever the light or dark palette changes.
pub fn apply(cx: &mut App) {
    let mode = if theme::is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    if Theme::global(cx).mode != mode {
        // Changing mode loads the kit's own colours; ours go on in a second edit.
        Theme::change(mode, None, cx);
    }
    Theme::update(cx, |kit| {
        kit.font_family = theme::ui_font();
        // The kit sets the window's rem from this; 16 keeps every `rems` size of the app as it was.
        kit.font_size = px(16.);
        kit.mono_font_family = theme::code_font();
        kit.mono_font_size = px(12.);
        kit.radius = px(3.);
        kit.radius_lg = px(4.);
        // Hairlines carry focus here; a ring outside the field is not part of the design.
        kit.focus_ring = false;
        let c = &mut kit.colors;
        c.background = theme::editor();
        c.foreground = theme::text();
        c.border = theme::hairline();
        c.input = theme::hairline();
        c.ring = theme::accent();
        c.caret = theme::caret();
        c.selection = theme::selection();
        c.muted = theme::ground();
        c.muted_foreground = theme::placeholder();
        c.accent = theme::selected_row();
        c.accent_foreground = theme::text();
        c.popover = theme::panel();
        c.popover_foreground = theme::text();
        // Checkboxes, switches and other marks of choice are in the accent; the
        // filled button is `button_primary` below.
        c.primary = theme::accent();
        c.primary_hover = theme::accent();
        c.primary_active = theme::accent();
        c.primary_foreground = theme::on_accent();
        c.button = theme::panel();
        c.button_hover = theme::selected_row();
        c.button_active = theme::selected_row();
        c.button_foreground = theme::text();
        // The one filled button of a page: fill `text`, label `ground` (DESIGN.md, Buttons).
        c.button_primary = theme::text();
        c.button_primary_hover = theme::text();
        c.button_primary_active = theme::text();
        c.button_primary_foreground = theme::ground();
        c.button_danger = theme::error();
        c.button_danger_hover = theme::error();
        c.button_danger_active = theme::error();
        c.button_danger_foreground = theme::on_accent();
        c.button_secondary = theme::panel();
        c.button_secondary_hover = theme::selected_row();
        c.button_secondary_active = theme::selected_row();
        c.button_secondary_foreground = theme::text();
        c.secondary = theme::panel();
        c.secondary_hover = theme::selected_row();
        c.secondary_active = theme::selected_row();
        c.secondary_foreground = theme::text();
        c.danger = theme::error();
        c.danger_hover = theme::error();
        c.danger_active = theme::error();
        c.danger_foreground = theme::on_accent();
        c.link = theme::accent();
        c.link_hover = theme::accent();
        c.link_active = theme::accent();
        c.list = theme::panel();
        c.list_hover = theme::selected_row();
        c.list_active = theme::selected_row();
        c.list_active_border = theme::selected_row();
        c.scrollbar = theme::panel();
        c.scrollbar_thumb = theme::hairline_strong();
        c.scrollbar_thumb_hover = theme::muted();
        c.title_bar = theme::panel();
        c.title_bar_border = theme::hairline();
        c.status_bar = theme::panel();
        c.status_bar_border = theme::hairline();
        c.sidebar = theme::ground();
        c.sidebar_foreground = theme::text();
        c.sidebar_border = theme::hairline();
        c.sidebar_accent = theme::selected_row();
        c.sidebar_accent_foreground = theme::text();
        c.tab_bar = theme::panel();
        c.tab = theme::panel();
        c.tab_active = theme::panel();
        c.tab_foreground = theme::muted();
        c.tab_active_foreground = theme::text();
        c.window_border = theme::window_border();
        c.overlay = gpui::transparent_black();
    });
}
