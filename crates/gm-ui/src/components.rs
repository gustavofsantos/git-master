//! `GitMaster`'s component collection: the v2 design's vocabulary, built on GPUI
//! Kit. Screens compose these and never style a button or a dialog by hand.
//!
//! - Actions, from loud to quiet (the v2 action ladder): `action` with
//!   `Tone::Primary` (the one filled button of a surface), `Tone::Destructive`
//!   (the confirm of a dialog that deletes) or `Tone::Quiet` (no fill:
//!   Cancel); `inline_action` (outlined, for a row, a chunk or a panel).
//! - Page parts (v2): `primary_action` (the page's one filled button, 44 px,
//!   with `consequence` under it), `scope_pill` (what the page shows, after its
//!   title), `overflow_button` (⋯, the rest of the page's actions),
//!   `quiet_link` and `section_heading`; the List + Inspector archetype:
//!   `page_header`, `list_row`, `inspector`, `inspector_title`, `detail_link`,
//!   `chip`, `tag` and `quiet_button`.
//! - Choices: `segmented` (a two- or three-way switch), `tabs`, `check_row`,
//!   `selection_mark`.
//! - Dialogs: `dialog_layer` (centred under the top, closes on a click
//!   outside, keeps Tab inside), `dialog_panel` (the floating panel),
//!   `dialog_title`, `dialog_text`, `dialog_error` and `dialog_buttons`.

pub use gpui::component::Disableable;
use gpui::component::Sizable as _;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::tab::{Tab, TabBar};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};

use crate::icon::{self, Icon};
use crate::theme;
use crate::{FocusNext, FocusPrev};

/// Dialogs sit this far below the top of the window (DESIGN.md, Dialogs).
pub const DIALOG_TOP: f32 = 96.;
/// The usual dialog width.
pub const DIALOG_WIDTH: f32 = 520.;
/// Buttons of a dialog are 26 px tall.
const BUTTON_HEIGHT: f32 = 22.;

/// How loud an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Destructive,
    Quiet,
}

/// An action button. While `running`, it shows its running label (such as
/// "Dropping…"), dims and takes no click (DESIGN.md, Buttons).
pub fn action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    tone: Tone,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let button = Button::new(id)
        .label(label)
        .small()
        .h(px(BUTTON_HEIGHT))
        .font_weight(FontWeight::MEDIUM)
        .on_click(on_click);
    match tone {
        Tone::Primary => button.primary(),
        Tone::Destructive => button.danger(),
        Tone::Quiet => button.ghost(),
    }
}

/// An outlined small action for a row, a chunk header or a detail panel; give
/// it `.on_click`. A muted one may still take the click, so the action can say
/// why it cannot run.
pub fn inline_action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    colour: gpui::Hsla,
) -> Button {
    Button::new(id)
        .label(label)
        .xsmall()
        .outline()
        .text_color(colour)
}

/// A switch between a few labels, the chosen one raised. `on_select` gets the
/// index clicked.
pub fn segmented(
    id: impl Into<gpui::ElementId>,
    labels: &[&'static str],
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    let id: gpui::ElementId = id.into();
    let on_select = std::rc::Rc::new(on_select);
    div()
        .id(id.clone())
        .flex_none()
        .flex()
        .flex_row()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(3.))
        .bg(theme::ground())
        .children(labels.iter().enumerate().map(|(index, label)| {
            let on_select = on_select.clone();
            let chosen = index == selected;
            div()
                .id(SharedString::from(format!("{id}-{index}")))
                .h(px(22.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(3.))
                .cursor_pointer()
                .whitespace_nowrap()
                .when(chosen, |item| {
                    item.bg(theme::hairline()).text_color(theme::text())
                })
                .when(!chosen, |item| {
                    item.text_color(theme::muted())
                        .hover(|style| style.text_color(theme::text()))
                })
                .child(*label)
                .on_click(move |_, window, cx| on_select(index, window, cx))
        }))
}

/// `action` whose label is an element rather than text, such as a branch
/// name cut to fit.
pub fn action_with(
    id: impl Into<gpui::ElementId>,
    content: impl IntoElement,
    tone: Tone,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let button = Button::new(id)
        .small()
        .h(px(BUTTON_HEIGHT))
        .font_weight(FontWeight::MEDIUM)
        .child(content)
        .on_click(on_click);
    match tone {
        Tone::Primary => button.primary(),
        Tone::Destructive => button.danger(),
        Tone::Quiet => button.ghost(),
    }
}

/// The height of a page's primary action.
pub const PRIMARY_HEIGHT: f32 = 24.;

/// The page's one filled action: verb and object, full width, 44 px. When it
/// cannot run it is outlined with muted text and still takes the click, so the
/// action can say why; the line under it (`consequence`) gives the reason.
pub fn primary_action(
    id: impl Into<gpui::ElementId>,
    content: impl IntoElement,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let tone = if enabled { Tone::Primary } else { Tone::Quiet };
    action_with(id, content, tone, on_click)
        .h(px(PRIMARY_HEIGHT))
        .rounded(px(4.))
        .when(!enabled, |button| {
            button
                .border_1()
                .border_color(theme::hairline_strong())
                .text_color(theme::muted())
        })
}

/// The line under a primary action: what it will do, or why it cannot.
pub fn consequence(text: impl Into<SharedString>, blocked: bool) -> Div {
    div()
        .text_xs()
        .text_center()
        .text_color(if blocked {
            theme::warn_fg()
        } else {
            theme::muted()
        })
        .child(text.into())
}

/// What a page shows, after its title ("against main ▾"): a rounded pill that
/// opens the choices. Give it `.on_mouse_down`.
pub fn scope_pill(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .rounded(px(3.))
        .bg(theme::ground())
        .cursor_pointer()
        .hover(|style| style.bg(theme::hairline()))
        .child(div().whitespace_nowrap().child(label.into()))
        .child(div().text_color(theme::muted()).child("▾"))
}

/// A secondary action drawn in the open: an outlined 22 px button with its Phosphor icon and
/// label. The rest of a page's actions sit beside the primary one, never behind a menu.
pub fn action_button(
    id: impl Into<gpui::ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(BUTTON_HEIGHT))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .whitespace_nowrap()
        .rounded(px(4.))
        .border_1()
        .border_color(theme::hairline_strong())
        .cursor_pointer()
        .hover(|style| style.bg(theme::selected_row()))
        .child(icon::view(icon, px(13.), theme::text()))
        .child(label.into())
        .on_click(on_click)
}

/// A quiet action that reads as a link, in the accent.
pub fn quiet_link(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .whitespace_nowrap()
        .text_color(theme::accent())
        .cursor_pointer()
        .hover(gpui::Styled::underline)
        .child(label.into())
        .on_click(on_click)
}

/// A section's heading inside a list: its name in small capitals, and a muted
/// detail on the right.
pub fn section_heading(title: &'static str, detail: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .h(px(24.))
        .px_3()
        .flex()
        .flex_row()
        .items_end()
        .justify_between()
        .pb_1()
        .text_xs()
        .text_color(theme::muted())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.to_uppercase()),
        )
        .child(div().child(detail.into()))
}

/// The 60 px header of a page: its title and, muted after it, a count or a
/// detail. Callers add the page's controls.
pub fn page_header(title: &'static str, detail: Option<String>) -> Div {
    div()
        .flex_none()
        .h(px(36.))
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(theme::hairline())
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(detail.map(|detail| div().flex_none().text_color(theme::muted()).child(detail)))
}

/// A row of a page's list, `height` tall whatever room the list has (it never shrinks: the
/// list scrolls instead), rounded; the selected one is raised.
pub fn list_row(
    id: impl Into<gpui::ElementId>,
    height: f32,
    selected: bool,
    zebra: bool,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .h(px(height))
        .flex_none()
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .cursor_pointer()
        .when(zebra, |row| row.bg(theme::zebra()))
        .when(selected, |row| row.bg(theme::selected_row()))
        .when(!selected, |row| {
            row.hover(|style| style.bg(theme::ground()))
        })
}

/// The panel at the right of a List + Inspector page: the selected item's
/// details and its primary action.
pub fn inspector() -> Div {
    div()
        .w(px(340.))
        .flex_none()
        .h_full()
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .border_l_1()
        .border_color(theme::hairline())
}

/// The inspector's title: the item's name, a muted line under it, and the ⋯
/// button that opens the item's menu.
pub fn inspector_title(
    name: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    more: gpui::Stateful<Div>,
) -> Div {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name.into()),
                )
                .child(div().text_color(theme::muted()).child(detail.into())),
        )
        .child(more)
}

/// The ⋯ of an inspector, which opens the item's menu where the pointer is.
pub fn more_button(id: impl Into<gpui::ElementId>) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(24.))
        .h(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::selected_row()))
        .child(icon::view(Icon::DotsThree, px(16.), theme::text()))
}

/// A secondary action of the inspector: an outlined 22 px button, visible, never in a menu
/// (DESIGN.md, Actions). Callers lay them out in a wrapping row.
pub fn detail_link(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(BUTTON_HEIGHT))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .whitespace_nowrap()
        .rounded(px(4.))
        .border_1()
        .border_color(theme::hairline_strong())
        .cursor_pointer()
        .hover(|style| style.bg(theme::selected_row()))
        .child(label.into())
        .on_click(on_click)
}

/// An outlined 22 px button with its Phosphor icon before the label, such as "Lock" with a
/// padlock. `colour` paints both; a button that cannot run (`enabled` false) is dimmed and takes
/// no click.
pub fn icon_link(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    glyph: Icon,
    colour: gpui::Hsla,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    let button = div()
        .id(id)
        .h(px(BUTTON_HEIGHT))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .whitespace_nowrap()
        .rounded(px(4.))
        .border_1()
        .border_color(theme::hairline_strong())
        .text_color(colour)
        .child(icon::view(glyph, px(13.), colour))
        .child(label.into());
    if enabled {
        button
            .cursor_pointer()
            .hover(|style| style.bg(theme::selected_row()))
            .on_click(on_click)
    } else {
        button.opacity(0.45)
    }
}

/// A rounded fact about the item, such as "2 ahead"; `warn` tints it.
pub fn chip(text: impl Into<SharedString>, warn: bool) -> Div {
    div()
        .flex_none()
        .h(px(20.))
        .px_2p5()
        .flex()
        .items_center()
        .rounded(px(3.))
        .text_xs()
        .when(warn, |chip| {
            chip.bg(theme::warn_bg()).text_color(theme::warn_fg())
        })
        .when(!warn, |chip| chip.bg(theme::ground()))
        .child(text.into())
}

/// A small tag after a name, such as "Current" or "Missing".
pub fn tag(text: &'static str, text_color: gpui::Hsla, background: gpui::Hsla) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .rounded(px(3.))
        .text_xs()
        .bg(background)
        .text_color(text_color)
        .child(text)
}

/// A quiet button of a page header, such as "New Branch…".
pub fn quiet_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .outline()
        .label(label)
        .h(px(BUTTON_HEIGHT))
        .on_click(on_click)
}

/// `action` with the running state: the label changes and the button rests.
pub fn running_action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    running_label: impl Into<SharedString>,
    running: bool,
    tone: Tone,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label = if running {
        running_label.into()
    } else {
        label.into()
    };
    action(id, label, tone, on_click)
        .disabled(running)
        .when(running, |button| button.opacity(0.5))
}

/// Where a dialog of `width` starts: centred in the window.
pub fn dialog_left(window: &Window, width: f32) -> f32 {
    ((f32::from(window.viewport_size().width) - width) / 2.).max(0.)
}

/// A floating layer over the window: `panel` above a backdrop that is not dimmed
/// and calls `on_outside` when clicked.
pub fn modal(panel: impl IntoElement, on_outside: impl Fn(&mut Window, &mut App) + 'static) -> Div {
    let outside = div().absolute().size_full().occlude().on_mouse_down(
        MouseButton::Left,
        move |_, window, cx| {
            on_outside(window, cx);
        },
    );
    div().absolute().inset_0().child(outside).child(panel)
}

/// Keeps Tab inside a dialog that has nothing else to reach.
pub fn trap_tab(panel: Div) -> Div {
    panel
        .capture_action(|_: &FocusNext, _, cx| cx.stop_propagation())
        .capture_action(|_: &FocusPrev, _, cx| cx.stop_propagation())
}

/// The layer of an open dialog: centred, closes on a click outside, keeps Tab
/// inside. `panel` gets the left edge and comes from `dialog_panel`.
pub fn dialog_layer(
    window: &Window,
    width: f32,
    panel: impl FnOnce(f32) -> Div,
    on_outside: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    modal(trap_tab(panel(dialog_left(window, width))), on_outside)
}

/// The floating panel of a dialog, placed by `dialog_layer`.
pub fn dialog_panel(left: f32, width: f32) -> Div {
    div()
        .absolute()
        .top(px(DIALOG_TOP))
        .left(px(left))
        .w(px(width))
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::hairline_strong())
        .rounded_md()
        .shadow_lg()
        .occlude()
}

pub fn dialog_title(title: impl IntoElement) -> Div {
    div()
        .text_color(theme::text())
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
}

pub fn dialog_text(text: impl IntoElement) -> Div {
    div().text_sm().text_color(theme::text()).child(text)
}

pub fn dialog_error(text: impl IntoElement) -> Div {
    div().text_sm().text_color(theme::error()).child(text)
}

/// The button row of a dialog, right-aligned: Cancel, then the action.
pub fn dialog_buttons(buttons: impl IntoIterator<Item = Button>) -> Div {
    div()
        .flex()
        .flex_row()
        .justify_end()
        .items_center()
        .gap_2()
        .children(buttons)
}

/// Git's output in a dialog: an inset block of code lines on `ground`, then a
/// muted line for what was left out (DESIGN.md, Dialogs).
pub fn dialog_output<'a>(lines: impl IntoIterator<Item = &'a str>, more: Option<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .p_2()
        .rounded_sm()
        .bg(theme::ground())
        .font_family(theme::code_font())
        .text_xs()
        .text_color(theme::text())
        .children(lines.into_iter().map(|line| div().child(line.to_owned())))
        .children(more.map(|label| div().pt_1().text_color(theme::muted()).child(label)))
}

/// A checkbox with its label, such as the confirmation a destructive dialog asks
/// for. `on_toggle` runs on a click; the owner keeps the state.
pub fn check_row(
    id: impl Into<gpui::ElementId>,
    checked: bool,
    label: impl Into<SharedString>,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> Checkbox {
    Checkbox::new(id)
        .checked(checked)
        .label(label.into())
        .text_sm()
        .on_click(move |_, window, cx| on_toggle(window, cx))
}

/// A hint card for `.tooltip(...)`: the full name of an item or the title of an
/// icon-only button's action (DESIGN.md, Notices and tooltips).
pub fn hint(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let text: SharedString = text.into();
    move |window, cx| gpui::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
}

/// How much of a file or folder is chosen: all, part, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    All,
    Part,
    None,
}

/// The tri-state box of a file or folder row (checked, a dash, empty). A press
/// on it runs `on_press` and stays off the row, so it never selects the row.
pub fn selection_mark(
    id: impl Into<gpui::ElementId>,
    mark: Mark,
    on_press: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex_none()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            on_press(window, cx);
        })
        .child(
            Checkbox::new(id)
                .checked(mark == Mark::All)
                .indeterminate(mark == Mark::Part)
                .tab_stop(false),
        )
}

/// One tab of a `tabs` strip: its name and, when it has one, a count.
pub struct TabItem {
    pub label: SharedString,
    pub count: Option<usize>,
}

impl TabItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            count: None,
        }
    }
}

/// A page's tab strip: the tab shown is underlined in the accent; a click
/// calls `on_select` with the tab's index.
pub fn tabs(
    id: impl Into<gpui::ElementId>,
    items: impl IntoIterator<Item = TabItem>,
    selected: usize,
    on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> TabBar {
    TabBar::new(id)
        .underline()
        .small()
        .selected_index(selected)
        .children(items.into_iter().map(|item| {
            let tab = Tab::new().label(item.label);
            match item.count {
                Some(count) => tab.suffix(
                    div()
                        .ml_1()
                        .px_1()
                        .rounded_sm()
                        .bg(theme::selected_row())
                        .text_xs()
                        .text_color(theme::accent())
                        .child(count.to_string()),
                ),
                None => tab,
            }
        }))
        .on_click(move |index, window, cx| on_select(*index, window, cx))
}

/// A shortcut as keycaps for a button or a legend: ⇧ ↵ and ⌫ are Phosphor icons, ⌘ too on
/// macOS (elsewhere the key is Ctrl, which has no icon), and the rest is text. DESIGN.md,
/// Shortcuts: never the Unicode glyphs.
pub fn keys(shortcut: &str) -> Div {
    let colour = theme::muted();
    let mut row = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.))
        .text_xs()
        .text_color(colour);
    let mut text = String::new();
    let flush = |row: Div, text: &mut String| {
        if text.is_empty() {
            row
        } else {
            row.child(std::mem::take(text))
        }
    };
    for glyph in shortcut.chars() {
        let icon = match glyph {
            '⇧' => Some(Icon::Shift),
            '↵' => Some(Icon::Return),
            '⌫' => Some(Icon::Backspace),
            '⌘' if cfg!(target_os = "macos") => Some(Icon::Command),
            _ => None,
        };
        match (icon, glyph) {
            (Some(icon), _) => {
                row = flush(row, &mut text);
                row = row.child(icon::view(icon, px(11.), colour));
            }
            (None, '⌘') => text.push_str("Ctrl+"),
            (None, other) => text.push(other),
        }
    }
    flush(row, &mut text)
}
