//! The Settings page: a section list on the left, the section's settings on the right. The only
//! section so far is Appearance, with the font code is drawn in. A change applies at once and is
//! saved to `~/.gitconfig` in the background; there is no Save button.
//!
//! The Family field opens a list under it: a filter, a Monospaced / All switch and one row per
//! family, each drawn in its own face. A pick applies the family and closes the list.

use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use crate::components;
use crate::font_choice::{self, FontEntry};
use crate::icon::{self, Icon};
use crate::text_area::{Down, Newline, TextArea, Up};
use crate::theme;
use crate::view::{Screen, StatusView};

const NAV_WIDTH: f32 = 176.;
const LABEL_WIDTH: f32 = 140.;
const FIELD_WIDTH: f32 = 300.;
const PICKER_WIDTH: f32 = 440.;
const LIST_ROWS: f32 = 10.;
const ROW_HEIGHT: f32 = 24.;
const PREVIEW: [(Mark, &str); 5] = [
    (
        Mark::Context,
        "let family = pick(installed, CODE_PREFERENCES, CODE_FALLBACK);",
    ),
    (Mark::Removed, "CODE_FAMILY.set(family.to_owned());"),
    (Mark::Added, "CODE_FAMILY.set(family.to_owned()).ok();"),
    (Mark::Context, "// 0O 1lI {} [] () => != === -> ::"),
    (
        Mark::Context,
        "// 4ac1056 8d3f2a1  crates/gm-ui/src/theme.rs",
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Context,
    Added,
    Removed,
}

/// The family list open under the Family field.
pub(crate) struct FontPicker {
    pub(crate) open: bool,
    pub(crate) filter: Entity<TextArea>,
    pub(crate) pick: usize,
    /// Whether the list shows every family, not only the monospaced ones.
    pub(crate) all: bool,
}

impl FontPicker {
    pub(crate) fn new(filter: Entity<TextArea>) -> Self {
        Self {
            open: false,
            filter,
            pick: 0,
            all: false,
        }
    }
}

impl StatusView {
    /// Opens the Settings page. The families are measured the first time.
    pub(crate) fn show_settings(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Settings;
        if self.font_entries.is_none() {
            self.font_entries = Some(measure_fonts(cx));
        }
        cx.notify();
    }

    fn open_font_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.font_picker.open {
            self.close_font_picker(window, cx);
            return;
        }
        self.font_picker.open = true;
        self.font_picker.pick = 0;
        let filter = self.font_picker.filter.clone();
        filter.update(cx, |area, cx| area.set_text("", cx));
        filter.update(cx, |area, cx| area.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn close_font_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.font_picker.open = false;
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// The filter changed: the highlight goes back to the first line.
    pub(crate) fn on_font_filter_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.font_picker.filter.read(cx).text().to_owned();
        if text.contains('\n') {
            let first = text.lines().next().unwrap_or("").to_owned();
            self.font_picker
                .filter
                .update(cx, |area, cx| area.set_text(&first, cx));
            return;
        }
        self.font_picker.pick = 0;
        cx.notify();
    }

    /// Escape clears a typed filter first; with nothing typed it closes the list.
    pub(crate) fn on_font_filter_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.font_picker.filter.read(cx).text().is_empty() {
            self.close_font_picker(window, cx);
        } else {
            self.font_picker.filter.update(cx, TextArea::clear);
        }
    }

    fn font_choices(&self, cx: &Context<Self>) -> Vec<FontEntry> {
        let filter = self.font_picker.filter.read(cx).text().to_owned();
        font_choice::visible(
            self.font_entries.as_deref().unwrap_or_default(),
            &filter,
            self.font_picker.all,
        )
        .into_iter()
        .cloned()
        .collect()
    }

    fn move_font_pick(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.font_choices(cx).len();
        if count == 0 {
            return;
        }
        let pick = self.font_picker.pick.min(count - 1);
        self.font_picker.pick = if down {
            (pick + 1).min(count - 1)
        } else {
            pick.saturating_sub(1)
        };
        cx.notify();
    }

    fn enter_font_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.font_choices(cx);
        if let Some(entry) = list.get(self.font_picker.pick.min(list.len().saturating_sub(1))) {
            self.set_code_font(Some(entry.name.clone()), cx);
            self.close_font_picker(window, cx);
        }
    }

    /// Draws code in `family` from the next frame on and saves the choice; `None` goes back to
    /// the built-in list.
    pub(crate) fn set_code_font(&mut self, family: Option<String>, cx: &mut Context<Self>) {
        theme::set_code_font_choice(family.clone());
        if self.settings.code_font != family {
            self.settings.code_font = family;
            self.save_settings(cx);
        }
        cx.notify();
    }

    pub(crate) fn settings_page(&self, cx: &mut Context<Self>) -> Div {
        let nav = div()
            .w(px(NAV_WIDTH))
            .flex_none()
            .h_full()
            .p_1p5()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .h(px(ROW_HEIGHT))
                    .px_2()
                    .gap_2()
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .bg(theme::selection())
                    .child(icon::view(Icon::Gear, icon::SIZE, theme::text()).flex_none())
                    .child("Appearance"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .p_2()
                    .text_xs()
                    .text_color(theme::muted())
                    .child("Saved as you change them. No Save button."),
            );
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(components::page_header("Settings", None))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_row()
                    .child(nav)
                    .child(self.appearance_section(cx)),
            )
    }

    #[allow(clippy::too_many_lines)]
    fn appearance_section(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let chosen = theme::code_font_choice();
        let shown = theme::code_font();
        let installed = theme::code_choice_installed();
        let proportional = chosen.as_deref().is_some_and(|name| {
            font_choice::known_proportional(self.font_entries.as_deref().unwrap_or_default(), name)
        });
        let note = match (&chosen, installed, proportional) {
            (None, ..) => {
                "Default list: first installed of JetBrains Mono, SF Mono, Menlo, DejaVu Sans Mono."
                    .to_owned()
            }
            (Some(_), false, _) => "Not installed.".to_owned(),
            (Some(_), true, true) => "Installed, not monospaced.".to_owned(),
            (Some(_), true, false) => "Installed.".to_owned(),
        };
        let field = div()
            .id("code-font-field")
            .w(px(FIELD_WIDTH))
            .h(px(22.))
            .px_2()
            .gap_2()
            .flex()
            .items_center()
            .rounded(px(4.))
            .bg(theme::ground())
            .border_1()
            .border_color(if self.font_picker.open {
                theme::accent()
            } else {
                theme::hairline_strong()
            })
            .cursor_pointer()
            .text_xs()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.open_font_picker(window, cx);
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(shown.clone())
                    .text_color(if installed {
                        theme::text()
                    } else {
                        theme::warn_fg()
                    })
                    .child(chosen.clone().unwrap_or_else(|| shown.to_string())),
            )
            .child(icon::view(Icon::CaretDown, px(10.), theme::muted()).flex_none());
        let family = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(field)
                    .children(chosen.is_some().then(|| {
                        components::quiet_button(
                            "code-font-default",
                            "Use default",
                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.set_code_font(None, cx);
                            }),
                        )
                    })),
            )
            .children(self.font_picker.open.then(|| self.font_picker_view(cx)));
        let banner = (!installed || proportional).then(|| {
            let text = if installed {
                format!(
                    "{} is not monospaced. Columns in diffs and hashes will not line up.",
                    chosen.clone().unwrap_or_default()
                )
            } else {
                format!(
                    "{} is not installed. Showing {}.",
                    chosen.clone().unwrap_or_default(),
                    shown
                )
            };
            div()
                .min_h(px(30.))
                .px_4()
                .py_1p5()
                .flex()
                .items_center()
                .gap_2()
                .bg(theme::warn_bg())
                .border_b_1()
                .border_color(theme::hairline())
                .text_xs()
                .text_color(theme::warn_fg())
                .child(text)
        });
        div()
            .id("settings-appearance")
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(group_head(
                "CODE FONT",
                "Monospaced text: code, hashes, paths, Git output",
            ))
            .child(setting_row("Family", family, note))
            .children(banner)
            .child(setting_row(
                "Applies to",
                div().flex().flex_wrap().gap_1p5().children(
                    [
                        "Diff and Review",
                        "Code viewer",
                        "Search results",
                        "Commit hashes and paths",
                        "Git commands output",
                        "Comment and commit boxes",
                    ]
                    .map(|text| components::chip(text, false)),
                ),
                String::new(),
            ))
            .child(setting_row(
                "Stored as",
                div()
                    .font_family(theme::code_font())
                    .text_xs()
                    .child("gitmaster.codeFont"),
                "In ~/.gitconfig, global. The terminal companion keeps its terminal font."
                    .to_owned(),
            ))
            .child(preview())
    }

    /// The list under the Family field: the filter, the Monospaced / All switch, the rows.
    #[allow(clippy::too_many_lines)]
    fn font_picker_view(&self, cx: &mut Context<Self>) -> Div {
        let list = self.font_choices(cx);
        let (mono, total) = font_choice::counts(self.font_entries.as_deref().unwrap_or_default());
        let highlighted = self.font_picker.pick.min(list.len().saturating_sub(1));
        let target = self.font_picker.filter.clone();
        let chosen = theme::code_font();
        let up = cx.entity().downgrade();
        let down = up.clone();
        let enter = up.clone();
        let count = list.len();
        let view = cx.entity().downgrade();
        let switch = components::segmented(
            "font-scope",
            &["Monospaced", "All"],
            usize::from(self.font_picker.all),
            move |index, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.font_picker.all = index == 1;
                    this.font_picker.pick = 0;
                    cx.notify();
                });
            },
        );
        div()
            .w(px(PICKER_WIDTH))
            .flex()
            .flex_col()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::hairline_strong())
            .rounded(px(4.))
            .overflow_hidden()
            .capture_action(move |_: &Up, _, cx| {
                let _ = up.update(cx, |this, cx| this.move_font_pick(false, cx));
                cx.stop_propagation();
            })
            .capture_action(move |_: &Down, _, cx| {
                let _ = down.update(cx, |this, cx| this.move_font_pick(true, cx));
                cx.stop_propagation();
            })
            .capture_action(move |_: &Newline, window, cx| {
                let _ = enter.update(cx, |this, cx| this.enter_font_pick(window, cx));
                cx.stop_propagation();
            })
            .child(
                div()
                    .p_1p5()
                    .gap_1p5()
                    .flex()
                    .flex_row()
                    .items_center()
                    .border_b_1()
                    .border_color(theme::hairline())
                    .child(
                        div()
                            .flex_1()
                            .h(px(22.))
                            .px_2()
                            .gap_1p5()
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .bg(theme::ground())
                            .border_1()
                            .border_color(theme::accent())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                                    target.update(cx, |area, cx| area.focus(window, cx));
                                }),
                            )
                            .child(icon::view(
                                Icon::MagnifyingGlass,
                                icon::SMALL,
                                theme::muted(),
                            ))
                            .child(div().flex_1().child(self.font_picker.filter.clone())),
                    )
                    .child(switch),
            )
            .child(
                div()
                    .id("font-rows")
                    .max_h(px(ROW_HEIGHT * LIST_ROWS))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(list.into_iter().enumerate().map(|(at, entry)| {
                        let current = entry.name.eq_ignore_ascii_case(&chosen);
                        let name = entry.name.clone();
                        let family: SharedString = entry.name.clone().into();
                        div()
                            .id(SharedString::from(format!("font-row-{at}")))
                            .flex_none()
                            .h(px(ROW_HEIGHT))
                            .px_2()
                            .gap_2()
                            .flex()
                            .items_center()
                            .text_xs()
                            .cursor_pointer()
                            .when(at % 2 == 1, |row| row.bg(theme::zebra()))
                            .when(at == highlighted, |row| row.bg(theme::selection()))
                            .child(div().w(px(14.)).flex_none().children(
                                current.then(|| icon::view(Icon::Check, px(12.), theme::accent())),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(family.clone())
                                    .child(entry.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(theme::muted())
                                    .font_family(family)
                                    .child("Aa 0O 1lI {}"),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                    this.set_code_font(Some(name.clone()), cx);
                                    this.close_font_picker(window, cx);
                                }),
                            )
                    })),
            )
            .child(
                div()
                    .h(px(22.))
                    .px_2()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(theme::hairline())
                    .text_xs()
                    .text_color(theme::muted())
                    .child(format!(
                        "{count} of {} · {mono} monospaced, {total} installed",
                        if self.font_picker.all { total } else { mono }
                    )),
            )
    }
}

/// Measures every family the system has: monospaced when `i` and `M` advance alike.
fn measure_fonts<T: 'static>(cx: &mut Context<T>) -> Vec<FontEntry> {
    let system = cx.text_system().clone();
    theme::installed_fonts()
        .into_iter()
        .map(|name| {
            let id = system.resolve_font(&gpui::font(name.clone()));
            let size = px(12.);
            let advance = |ch| {
                system
                    .advance(id, size, ch)
                    .map_or(0., |advance| f32::from(advance.width))
            };
            FontEntry {
                mono: font_choice::is_monospaced(advance('i'), advance('M')),
                name,
            }
        })
        .collect()
}

fn group_head(title: &'static str, detail: &'static str) -> Div {
    div()
        .flex_none()
        .h(px(26.))
        .px_4()
        .flex()
        .items_center()
        .gap_2()
        .bg(theme::ground())
        .border_b_1()
        .border_color(theme::hairline())
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::muted())
        .child(title)
        .child(div().flex_1())
        .child(div().font_weight(FontWeight::NORMAL).child(detail))
}

fn setting_row(label: &'static str, control: impl IntoElement, note: String) -> Div {
    div()
        .flex_none()
        .min_h(px(34.))
        .px_4()
        .py_1p5()
        .gap_4()
        .flex()
        .flex_row()
        .items_start()
        .border_b_1()
        .border_color(theme::hairline())
        .child(
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .pt_0p5()
                .text_xs()
                .text_color(theme::muted())
                .child(label),
        )
        .child(div().flex_1().min_w(px(0.)).child(control))
        .child(
            div()
                .w(px(300.))
                .flex_none()
                .pt_0p5()
                .text_xs()
                .text_color(theme::muted())
                .child(note),
        )
}

/// A few diff lines in the family that is drawn now.
fn preview() -> Div {
    let family = theme::code_font();
    div().p_4().child(
        div()
            .flex()
            .flex_col()
            .rounded(px(4.))
            .overflow_hidden()
            .border_1()
            .border_color(theme::hairline())
            .bg(theme::editor())
            .child(
                div()
                    .h(px(22.))
                    .px_2()
                    .flex()
                    .items_center()
                    .bg(theme::ground())
                    .border_b_1()
                    .border_color(theme::hairline())
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::muted())
                    .child("PREVIEW"),
            )
            .children(PREVIEW.into_iter().map(|(mark, text)| {
                let (sign, fg, bg) = match mark {
                    Mark::Context => (" ", theme::text(), None),
                    Mark::Added => ("+", theme::added_fg(), Some(theme::added_bg())),
                    Mark::Removed => ("-", theme::removed_fg(), Some(theme::removed_bg())),
                };
                div()
                    .h(px(20.))
                    .px_2()
                    .gap_2()
                    .flex()
                    .items_center()
                    .font_family(family.clone())
                    .text_xs()
                    .whitespace_nowrap()
                    .text_color(fg)
                    .when_some(bg, gpui::Styled::bg)
                    .child(div().w(px(10.)).flex_none().child(sign))
                    .child(text)
            })),
    )
}
