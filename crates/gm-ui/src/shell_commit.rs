//! The commit box at the bottom of the left column: the message, its subject
//! counter and hint, the Commit button (the page's primary action) and the line
//! under it that says what the commit will do.

use gpui::{Context, Div, KeyDownEvent, div, prelude::*, px};

use crate::action_registry::{Action, Args};
use crate::components;
use crate::composer;
use crate::resize::{self, COMMIT};
use crate::resize_handle::{self, Edge};
use crate::theme;
use crate::view::StatusView;

/// The subject length a commit should not pass.
const SUBJECT_LIMIT: usize = 72;

/// The page's primary action under the message box: "Commit N Files ⌘↵". It
/// is filled when it can run; when not, it still takes the click so the action
/// says why.
fn commit_button(
    count: usize,
    enabled: bool,
    cx: &mut Context<StatusView>,
) -> gpui::component::button::Button {
    let label = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(commit_title(count))
        .child(div().opacity(0.7).child(crate::components::keys("⌘↵")));
    components::primary_action(
        "commit-button",
        label,
        enabled,
        cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
            this.run_action(Action::Commit, &Args::None, window, cx);
        }),
    )
}

/// The verb and object of the Commit button.
fn commit_title(count: usize) -> String {
    match count {
        0 => "Commit".to_owned(),
        1 => "Commit 1 File".to_owned(),
        n => format!("Commit {n} Files"),
    }
}

/// The line under the Commit button: what the commit will do, or why it cannot run yet, and
/// whether it is the reason. `name` is the one staged file's name, when there is one.
fn commit_consequence(
    count: usize,
    name: Option<&str>,
    branch: &str,
    has_message: bool,
) -> (String, bool) {
    if count == 0 {
        return ("Select the files to commit.".to_owned(), true);
    }
    if !has_message {
        return ("Write a message to commit.".to_owned(), true);
    }
    let what = match (count, name) {
        (1, Some(name)) => name.to_owned(),
        (1, None) => "1 file".to_owned(),
        (n, _) => format!("{n} files"),
    };
    (format!("Commits {what} to {branch}."), false)
}

impl StatusView {
    /// The commit box, with its message box `height` tall. Its top edge is the
    /// strip that resizes the message box.
    #[allow(clippy::too_many_lines)] // one block of widgets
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
        let title = member.map_or_default(crate::member_changes::committing_in);
        let enabled = self.commit_enabled(&text);
        let count = self.model.commit_staged_count();
        let staged_name = (count == 1)
            .then(|| {
                self.model
                    .entries()
                    .iter()
                    .find(|entry| entry.staged.is_some())
                    .map(|entry| file_name(&entry.path).to_owned())
            })
            .flatten();
        let (consequence, blocked) = commit_consequence(
            count,
            staged_name.as_deref(),
            &branch,
            !text.trim().is_empty(),
        );
        let button = commit_button(count, enabled, cx);
        let height_strip = resize_handle::handle(
            "commit-height-resize",
            Edge::Top,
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
            .p_2()
            .border_t_1()
            .border_color(theme::hairline())
            // The member line and the subject counter, only once there is something to say.
            .when(!title.is_empty() || subject > 0, |block| {
                block.child(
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
                                .text_xs()
                                .text_color(counter_colour)
                                .child(format!("{subject}/{SUBJECT_LIMIT}")),
                        ),
                )
            })
            // Typing does not notify this view, so every key asks for a redraw
            // in which the counter and hint are read again. The message sits in a filled
            // field (board ChangesV2).
            .child(
                div()
                    .h(px(height))
                    .px_2()
                    .py_1p5()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme::hairline())
                    .bg(theme::ground())
                    .capture_key_down(cx.listener(|_, _: &KeyDownEvent, _, cx| cx.notify()))
                    .child(self.composer.clone()),
            )
            .children(hint.map(|hint| div().text_color(theme::warn_fg()).child(hint)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(components::consequence(consequence, blocked).text_left()),
                    )
                    .child(button),
            )
            .child(height_strip)
    }

    /// Whether the Commit button is drawn enabled: something staged, in the repository the
    /// commit is made in, and a message.
    fn commit_enabled(&self, text: &str) -> bool {
        self.model.commit_staged_count() > 0 && !text.trim().is_empty()
    }
}

/// The last part of `path`.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_names_how_many_files_it_commits() {
        assert_eq!(commit_title(0), "Commit");
        assert_eq!(commit_title(1), "Commit 1 File");
        assert_eq!(commit_title(3), "Commit 3 Files");
    }

    #[test]
    fn the_line_under_says_what_the_commit_does_or_why_it_cannot() {
        assert_eq!(
            commit_consequence(1, Some("review.rs"), "feature/x", true),
            ("Commits review.rs to feature/x.".to_owned(), false)
        );
        assert_eq!(
            commit_consequence(3, None, "main", true),
            ("Commits 3 files to main.".to_owned(), false)
        );
        assert!(commit_consequence(0, None, "main", true).1);
        assert_eq!(
            commit_consequence(2, None, "main", false),
            ("Write a message to commit.".to_owned(), true)
        );
    }

    #[test]
    fn a_file_name_is_the_last_part_of_its_path() {
        assert_eq!(file_name("src/a/review.rs"), "review.rs");
        assert_eq!(file_name("a.txt"), "a.txt");
    }
}
