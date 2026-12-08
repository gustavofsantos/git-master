//! The message dialog: a title, Git's text and one OK button, for an operation
//! that did not do what it was asked (B2 stash apply and pop, B3 detached
//! checkout). A failure is several lines long, which the status bar cannot hold.
//! The text is cut at `SHOWN_LINES`, and the dialog closes on OK, Escape, Enter
//! or a click outside it.

use gpui::{Context, Div, FocusHandle, KeyDownEvent, Window, prelude::*};

use crate::components::{self, Tone};
use crate::view::StatusView;

/// How many lines of Git's text the message shows before it says how many are left.
pub(crate) const SHOWN_LINES: usize = 15;

/// The first `SHOWN_LINES` lines of Git's text, and how many lines follow them.
#[must_use]
pub(crate) fn excerpt(text: &str) -> (Vec<&str>, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let left = lines.len().saturating_sub(SHOWN_LINES);
    (lines.into_iter().take(SHOWN_LINES).collect(), left)
}

/// The line under the text that counts the lines left out, when there are any.
#[must_use]
pub(crate) fn more_label(left: usize) -> Option<String> {
    match left {
        0 => None,
        1 => Some("and 1 more line".to_owned()),
        n => Some(format!("and {n} more lines")),
    }
}

/// The message while it is open: its title, Git's text and the focus that
/// carries Enter and Escape.
pub(crate) struct MessageDialog {
    pub(crate) title: String,
    pub(crate) text: String,
    focus: FocusHandle,
}

impl StatusView {
    /// Opens the message `title` with `text`, and takes the keyboard for it.
    pub(crate) fn open_message(
        &mut self,
        title: String,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.message_dialog = Some(MessageDialog { title, text, focus });
        cx.notify();
    }

    pub(crate) fn close_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.message_dialog.take().is_some() {
            self.list_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// The message's layer, or nothing while it is closed.
    pub(crate) fn message_layer(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let dialog = self.message_dialog.as_ref()?;
        let view = cx.entity().downgrade();
        Some(components::dialog_layer(
            window,
            components::DIALOG_WIDTH,
            |left| message_panel(dialog, left, cx),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| this.close_message(window, cx));
            },
        ))
    }
}

fn message_panel(dialog: &MessageDialog, left: f32, cx: &Context<StatusView>) -> Div {
    let (shown, left_out) = excerpt(&dialog.text);
    components::dialog_panel(left, components::DIALOG_WIDTH)
        .track_focus(&dialog.focus)
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "escape" | "enter" => this.close_message(window, cx),
                _ => {}
            }
        }))
        .child(components::dialog_title(dialog.title.clone()))
        .child(components::dialog_output(shown, more_label(left_out)))
        .child(components::dialog_buttons([components::action(
            "message-ok",
            "OK",
            Tone::Primary,
            cx.listener(|this, _, window, cx| this.close_message(window, cx)),
        )]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(count: usize) -> String {
        (1..=count)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_text_of_fifteen_lines_or_fewer_is_shown_whole() {
        let text = lines_of(SHOWN_LINES);
        let (shown, left) = excerpt(&text);
        assert_eq!(shown.len(), SHOWN_LINES);
        assert_eq!(left, 0);
        assert_eq!(more_label(left), None);
    }

    #[test]
    fn a_longer_text_is_cut_at_fifteen_lines_and_counts_the_rest() {
        let text = lines_of(18);
        let (shown, left) = excerpt(&text);
        assert_eq!(shown.len(), SHOWN_LINES);
        assert_eq!(shown.last(), Some(&"line 15"));
        assert_eq!(left, 3);
        assert_eq!(more_label(left).as_deref(), Some("and 3 more lines"));
        assert_eq!(more_label(1).as_deref(), Some("and 1 more line"));
    }

    #[test]
    fn git_conflict_lines_are_shown_as_git_wrote_them() {
        let text = "CONFLICT (content): Merge conflict in a.txt\nThe stash entry is kept in case you need it again.";
        let (shown, left) = excerpt(text);
        assert_eq!(
            shown,
            [
                "CONFLICT (content): Merge conflict in a.txt",
                "The stash entry is kept in case you need it again."
            ]
        );
        assert_eq!(left, 0);
    }
}
