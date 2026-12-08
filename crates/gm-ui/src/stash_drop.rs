//! The drop dialog of a stash (B2). Dropping a stash removes its changes
//! from the stash list for good, so the dialog asks first and says what is lost.
//! The rules that say what the dialog shows are pure and tested here; the window
//! side is the `impl StatusView` at the bottom. A refusal (the list moved on) is
//! shown in the dialog, with Git's or the engine's message.

use gm_schema::{CommandKind, OperationId, OperationState, StashEntry};
use gpui::{Context, Div, FocusHandle, KeyDownEvent, Window, prelude::*};

use crate::components::{self, Tone};
use crate::stashes;
use crate::view::StatusView;

/// The line that says what dropping costs.
const LOST: &str =
    "Its changes are removed from the stash list and cannot be restored from GitMaster.";
/// The label of the destructive button.
pub(crate) const CONFIRM: &str = "Drop stash";

/// The title: which stash the drop is about, by its name.
#[must_use]
pub(crate) fn title(label: &str) -> String {
    format!("Drop {label}?")
}

/// The body: the stash's message, then what dropping it costs.
#[must_use]
pub(crate) fn lines(entry: &StashEntry) -> Vec<String> {
    vec![entry.message.clone(), LOST.to_owned()]
}

/// The notice when the drop succeeded.
#[must_use]
pub(crate) fn dropped_notice(index: u32) -> String {
    format!("Dropped {}", stashes::label(index))
}

/// The drop in flight, and its outcome until the window takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The stash at this index is gone.
    Dropped(u32),
    /// The engine refused, with the message to show.
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Dropping {
    /// The operation in flight and the index of the stash it drops.
    pending: Option<(OperationId, u32)>,
    outcome: Option<Outcome>,
}

impl Dropping {
    pub(crate) fn start(&mut self, id: OperationId, index: u32) {
        self.pending = Some((id, index));
        self.outcome = None;
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn owns(&self, id: OperationId) -> bool {
        self.pending.is_some_and(|(pending, _)| pending == id)
    }

    /// Ends the drop with the operation's terminal `state`.
    pub(crate) fn settle(&mut self, state: OperationState, detail: Option<String>) {
        if !state.is_terminal() {
            return;
        }
        let Some((_, index)) = self.pending.take() else {
            return;
        };
        self.outcome = Some(if state == OperationState::Done {
            Outcome::Dropped(index)
        } else {
            let message = detail.unwrap_or_else(|| "The stash was not dropped.".to_owned());
            Outcome::Failed(message)
        });
    }

    pub(crate) fn take(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }
}

/// The dialog while it is open: the stash as the list had it when the dialog
/// opened, the focus that carries the keys and the error it shows.
pub(crate) struct DropStashDialog {
    pub(crate) entry: StashEntry,
    pub(crate) focus: FocusHandle,
    pub(crate) error: Option<String>,
}

impl StatusView {
    /// Opens the drop dialog for the listed stash `oid` at `index`. A stash the
    /// list no longer has gets a notice and no dialog.
    pub(crate) fn open_drop_stash_dialog(
        &mut self,
        index: u32,
        oid: &str,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self
            .model
            .stashes
            .entries()
            .iter()
            .find(|entry| entry.index == index && entry.oid == oid)
            .cloned()
        else {
            self.notify_user(
                &format!("{label} is no longer listed. Open the Stashes page again."),
                cx,
            );
            return;
        };
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.drop_stash_dialog = Some(DropStashDialog {
            entry,
            focus,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn close_drop_stash_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drop_stash_dialog.take().is_some() {
            self.list_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Enter and the drop button: sends the drop.
    pub(crate) fn submit_drop_stash(&mut self, cx: &mut Context<Self>) {
        if self.model.stash_drop.is_pending() {
            return;
        }
        let Some(dialog) = self.drop_stash_dialog.as_mut() else {
            return;
        };
        dialog.error = None;
        let (index, oid) = (dialog.entry.index, dialog.entry.oid.clone());
        let id = self.engine.dispatch(CommandKind::DropStash { index, oid });
        self.model.stash_drop.start(id, index);
        cx.notify();
    }

    /// Runs when the engine settles a drop. A dropped stash closes the dialog and
    /// says so; a refusal stays in the dialog with its message.
    pub(crate) fn on_stash_dropped(
        &mut self,
        outcome: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Outcome::Dropped(index) => {
                self.drop_stash_dialog = None;
                self.list_focus.focus(window, cx);
                self.notify_user(&dropped_notice(index), cx);
            }
            Outcome::Failed(message) => match self.drop_stash_dialog.as_mut() {
                Some(dialog) => dialog.error = Some(message),
                None => self.notify_user(&message, cx),
            },
        }
        cx.notify();
    }

    pub(crate) fn drop_stash_layer(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let dialog = self.drop_stash_dialog.as_ref()?;
        let view = cx.entity().downgrade();
        Some(components::dialog_layer(
            window,
            components::DIALOG_WIDTH,
            |left| self.drop_stash_panel(dialog, left, cx),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| this.close_drop_stash_dialog(window, cx));
            },
        ))
    }

    fn drop_stash_panel(&self, dialog: &DropStashDialog, left: f32, cx: &Context<Self>) -> Div {
        let pending = self.model.stash_drop.is_pending();
        let label = stashes::label(dialog.entry.index);
        components::dialog_panel(left, components::DIALOG_WIDTH)
            .track_focus(&dialog.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.close_drop_stash_dialog(window, cx),
                    "enter" => this.submit_drop_stash(cx),
                    _ => {}
                }
            }))
            .child(components::dialog_title(title(&label)))
            .children(
                lines(&dialog.entry)
                    .into_iter()
                    .map(components::dialog_text),
            )
            .children(dialog.error.clone().map(components::dialog_error))
            .child(components::dialog_buttons([
                components::action(
                    "drop-stash-cancel",
                    "Cancel",
                    Tone::Quiet,
                    cx.listener(|this, _, window, cx| this.close_drop_stash_dialog(window, cx)),
                ),
                components::running_action(
                    "drop-stash-confirm",
                    CONFIRM,
                    "Dropping…",
                    pending,
                    Tone::Destructive,
                    cx.listener(|this, _, _, cx| this.submit_drop_stash(cx)),
                ),
            ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(index: u32, message: &str) -> StashEntry {
        StashEntry {
            index,
            oid: "a".repeat(40),
            message: message.into(),
            branch: Some("main".into()),
            time: 1_000,
        }
    }

    #[test]
    fn the_title_names_the_stash_and_the_body_gives_its_message_and_the_cost() {
        assert_eq!(title("stash@{2}"), "Drop stash@{2}?");
        assert_eq!(lines(&entry(2, "On main: wip")), ["On main: wip", LOST]);
        assert!(LOST.contains("cannot be restored"));
    }

    #[test]
    fn the_notice_names_the_stash_that_was_dropped() {
        assert_eq!(dropped_notice(0), "Dropped stash@{0}");
        assert_eq!(dropped_notice(3), "Dropped stash@{3}");
    }

    #[test]
    fn a_drop_is_tracked_only_while_its_operation_runs() {
        let mut dropping = Dropping::default();
        dropping.start(OperationId(4), 1);
        assert!(dropping.is_pending());
        assert!(!dropping.owns(OperationId(3)));
        assert!(dropping.owns(OperationId(4)));
        dropping.settle(OperationState::Executing, None);
        assert!(dropping.is_pending());
        assert_eq!(dropping.take(), None);
        dropping.settle(OperationState::Done, None);
        assert_eq!(dropping.take(), Some(Outcome::Dropped(1)));
        assert!(!dropping.is_pending());
        assert_eq!(dropping.take(), None);
    }

    #[test]
    fn a_refused_drop_keeps_the_engines_message() {
        let mut dropping = Dropping::default();
        dropping.start(OperationId(5), 0);
        dropping.settle(
            OperationState::Failed,
            Some(gm_schema::STASH_LIST_CHANGED.into()),
        );
        assert_eq!(
            dropping.take(),
            Some(Outcome::Failed(gm_schema::STASH_LIST_CHANGED.to_owned()))
        );
    }

    #[test]
    fn a_failure_without_a_reason_says_the_stash_was_not_dropped() {
        let mut dropping = Dropping::default();
        dropping.start(OperationId(6), 0);
        dropping.settle(OperationState::Failed, None);
        assert_eq!(
            dropping.take(),
            Some(Outcome::Failed("The stash was not dropped.".to_owned()))
        );
    }
}
