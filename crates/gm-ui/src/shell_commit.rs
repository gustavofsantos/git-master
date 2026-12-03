//! The commit box at the bottom of the left column: the message, its subject
//! counter and hint, and the Commit button under it.

use gpui::{
    Context, Div, KeyDownEvent, MouseButton, MouseDownEvent, Stateful, div, prelude::*, px,
};

use crate::action_registry::{Action, Args};
use crate::composer;
use crate::name_fit::{self, name_label};
use crate::resize::{self, COMMIT};
use crate::resize_handle::{self, Edge};
use crate::theme;
use crate::view::StatusView;
use crate::window_chrome;

/// The subject length a commit should not pass.
const SUBJECT_LIMIT: usize = 72;

/// The commit button under the message box: the dark primary button when enabled, the panel with
/// muted text and an outline when not, so the label stays readable. A click commits.
fn commit_button(branch: &str, enabled: bool, cx: &mut Context<StatusView>) -> Stateful<Div> {
    let muted = theme::muted();
    // Enabled: the dark primary button. Disabled: the panel with muted text
    // and an outline, so the label stays readable.
    let (button_fill, button_text, button_edge) = if enabled {
        (theme::text(), theme::ground(), theme::text())
    } else {
        (theme::panel(), muted, theme::hairline_strong())
    };
    let full = branch.to_owned();
    div()
        .id("commit-button")
        .w_full()
        .when(name_fit::needs_hover(&full), |this| {
            this.tooltip(window_chrome::hint(full))
        })
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(button_edge)
        .bg(button_fill)
        .text_color(button_text)
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.run_action(Action::Commit, &Args::None, window, cx);
            }),
        )
        .child(commit_label(branch))
}

impl StatusView {
    /// The commit box, with its message box `height` tall. Its top edge is the
    /// strip that resizes the message box.
    pub(crate) fn commit_block(&self, height: f32, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let text = self.composer.read(cx).text(cx);
        let subject = composer::subject_len(&text);
        let hint = composer::subject_hint(&text);
        let counter_colour = if subject > SUBJECT_LIMIT {
            theme::error()
        } else {
            muted
        };
        // In a workspace the commit is made where the selected file lives: its member, on the
        // member's branch, or the workspace repository.
        let member = self.model.commit_member();
        let head = match member {
            Some(name) => self
                .model
                .member_statuses()
                .iter()
                .find(|status| status.member == name)
                .and_then(|status| status.status.as_ref())
                .and_then(|status| status.branch.head.as_deref()),
            None => self
                .model
                .status()
                .and_then(|status| status.branch.head.as_deref()),
        };
        let branch = head.unwrap_or("detached HEAD").to_owned();
        let title = member.map_or_else(
            || "Message".to_owned(),
            crate::member_changes::committing_in,
        );
        let enabled = self.commit_enabled(&text);
        let button = commit_button(&branch, enabled, cx);
        let height_strip = resize_handle::handle(
            "commit-height-resize",
            Edge::Bottom,
            height,
            COMMIT,
            |this: &mut StatusView, height, _| this.commit_height = height,
            |this: &mut StatusView, _| this.commit_height = resize::COMMIT_DEFAULT,
            cx,
        );
        div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .bg(theme::panel())
            .border_b_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_color(muted)
                    .child(title)
                    .child(
                        div()
                            .flex_none()
                            .font_family(theme::code_font())
                            .text_color(counter_colour)
                            .child(format!("{subject}/{SUBJECT_LIMIT}")),
                    ),
            )
            // Typing does not notify this view, so every key asks for a redraw
            // in which the counter and hint are read again.
            .child(
                div()
                    .h(px(height))
                    .capture_key_down(cx.listener(|_, _: &KeyDownEvent, _, cx| cx.notify()))
                    .child(self.composer.clone()),
            )
            .child(
                div()
                    .h(px(18.))
                    .text_color(theme::warn_fg())
                    .child(hint.unwrap_or("")),
            )
            .child(button)
            .child(height_strip)
    }

    /// Whether the Commit button is drawn enabled: something staged, in the repository the
    /// commit is made in, and a message.
    fn commit_enabled(&self, text: &str) -> bool {
        self.model.commit_staged_count() > 0 && !text.trim().is_empty()
    }
}

/// "Commit on" and the branch: the name is the part that gives way when the
/// panel is narrow, so the label never wraps inside the fixed-height button.
fn commit_label(branch: &str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w(px(0.))
        .overflow_hidden()
        .child(div().flex_none().whitespace_nowrap().child("Commit on "))
        .child(name_label(branch, &[]))
}
