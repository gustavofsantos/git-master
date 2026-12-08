//! The delete-branch dialog. Deleting a branch asks first: the dialog says what
//! Git will do, and one press deletes it safely (`git branch -d`). When Git
//! refuses because the branch has commits that are not merged, the dialog
//! shows Git's message and offers a force delete (`-D`) behind a checkbox that
//! is unticked, so the button stays off until the user ticks it. The rules are
//! pure and tested here; the window side is the `impl StatusView` at the bottom.

use gm_schema::{CommandKind, OperationId, OperationState};
use gpui::{Context, Div, FocusHandle, KeyDownEvent, Window, div, prelude::*};

use crate::components::{self, Disableable as _, Tone};
use crate::view::StatusView;

/// The checkbox that allows the force delete.
const CONFIRM_FORCE: &str = "Discard commits that exist only on this branch";
/// The text of the safe delete, before Git has refused anything.
const SAFE_BODY: &str =
    "Git deletes the branch only when its commits are merged into HEAD or its upstream.";

/// Whether Git's refusal of the safe delete is the unmerged one, which a force
/// delete can overcome. Git's message is English (the engine sets `LC_ALL=C`).
#[must_use]
pub(crate) fn is_unmerged(message: &str) -> bool {
    message.contains("is not fully merged")
}

/// Whether the delete button may be pressed. Before Git refuses, it always may;
/// after an unmerged refusal, only once the force checkbox is ticked.
#[must_use]
pub(crate) fn may_delete(refusal: Option<&str>, confirmed: bool) -> bool {
    refusal.is_none() || confirmed
}

/// The delete in flight, and its outcome until the window takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The branch is gone.
    Deleted(String),
    /// Git refused the safe delete: the branch has unmerged commits.
    Unmerged(String),
    /// Anything else, with Git's message or a plain one.
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Deleting {
    /// The operation in flight, the branch and whether it is a force delete.
    pending: Option<(OperationId, String, bool)>,
    outcome: Option<Outcome>,
}

impl Deleting {
    pub(crate) fn start(&mut self, id: OperationId, branch: String, force: bool) {
        self.pending = Some((id, branch, force));
        self.outcome = None;
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn owns(&self, id: OperationId) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(pending, _, _)| *pending == id)
    }

    /// Ends the delete with the operation's terminal `state`.
    pub(crate) fn settle(&mut self, state: OperationState, detail: Option<String>) {
        if !state.is_terminal() {
            return;
        }
        let Some((_, branch, force)) = self.pending.take() else {
            return;
        };
        self.outcome = Some(if state == OperationState::Done {
            Outcome::Deleted(branch)
        } else {
            let message = detail.unwrap_or_else(|| "The branch was not deleted.".to_owned());
            if !force && is_unmerged(&message) {
                Outcome::Unmerged(message)
            } else {
                Outcome::Failed(message)
            }
        });
    }

    pub(crate) fn take(&mut self) -> Option<Outcome> {
        self.outcome.take()
    }
}

/// The dialog while it is open: the branch, Git's refusal once it has come,
/// whether the force checkbox is ticked, the focus that carries the keys, and
/// the error it shows.
pub(crate) struct DeleteDialog {
    pub(crate) branch: String,
    /// Git's refusal of the safe delete, once it has refused as unmerged.
    pub(crate) refusal: Option<String>,
    pub(crate) confirmed: bool,
    pub(crate) focus: FocusHandle,
    pub(crate) error: Option<String>,
}

impl StatusView {
    /// Opens the dialog for the local branch `branch`.
    pub(crate) fn open_delete_branch_dialog(
        &mut self,
        branch: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.delete_dialog = Some(DeleteDialog {
            branch: branch.to_owned(),
            refusal: None,
            confirmed: false,
            focus,
            error: None,
        });
        cx.notify();
    }

    pub(crate) fn close_delete_branch_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.delete_dialog.take().is_some() {
            self.list_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Space and a click on the checkbox: ticks or unticks the force delete,
    /// when Git has refused and no delete is in flight.
    pub(crate) fn toggle_delete_force(&mut self, cx: &mut Context<Self>) {
        if self.model.branch_delete.is_pending() {
            return;
        }
        if let Some(dialog) = self
            .delete_dialog
            .as_mut()
            .filter(|dialog| dialog.refusal.is_some())
        {
            dialog.confirmed = !dialog.confirmed;
            cx.notify();
        }
    }

    /// Enter and the delete button: sends the safe delete, or the force delete
    /// once the checkbox is ticked after Git's refusal.
    pub(crate) fn submit_delete_branch(&mut self, cx: &mut Context<Self>) {
        if self.model.branch_delete.is_pending() {
            return;
        }
        let Some(dialog) = self.delete_dialog.as_mut() else {
            return;
        };
        if !may_delete(dialog.refusal.as_deref(), dialog.confirmed) {
            cx.notify();
            return;
        }
        dialog.error = None;
        let branch = dialog.branch.clone();
        let force = dialog.refusal.is_some();
        let id = self.engine.dispatch(CommandKind::DeleteBranch {
            name: branch.clone(),
            force,
        });
        self.model.branch_delete.start(id, branch, force);
        cx.notify();
    }

    /// Runs when the engine settles a delete. A deleted branch closes the
    /// dialog and says so; an unmerged refusal shows Git's message and the
    /// force checkbox; any other failure stays in the dialog.
    pub(crate) fn on_branch_delete_settled(
        &mut self,
        outcome: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Outcome::Deleted(branch) => {
                self.delete_dialog = None;
                self.list_focus.focus(window, cx);
                self.request_branch_list();
                self.notify_user(&format!("Deleted branch {branch}"), cx);
            }
            Outcome::Unmerged(message) => match self.delete_dialog.as_mut() {
                Some(dialog) => {
                    dialog.refusal = Some(message);
                    dialog.confirmed = false;
                    dialog.error = None;
                }
                None => self.notify_user(&message, cx),
            },
            Outcome::Failed(message) => match self.delete_dialog.as_mut() {
                Some(dialog) => dialog.error = Some(message),
                None => self.notify_user(&message, cx),
            },
        }
        cx.notify();
    }

    pub(crate) fn delete_branch_layer(&self, window: &Window, cx: &Context<Self>) -> Div {
        let Some(dialog) = self.delete_dialog.as_ref() else {
            return div();
        };
        let view = cx.entity().downgrade();
        components::dialog_layer(
            window,
            components::DIALOG_WIDTH,
            |left| self.delete_panel(dialog, left, cx),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| this.close_delete_branch_dialog(window, cx));
            },
        )
    }

    fn delete_panel(&self, dialog: &DeleteDialog, left: f32, cx: &Context<Self>) -> Div {
        let pending = self.model.branch_delete.is_pending();
        let allowed = !pending && may_delete(dialog.refusal.as_deref(), dialog.confirmed);
        let body: Vec<String> = match dialog.refusal.as_deref() {
            Some(message) => message.lines().map(str::to_owned).collect(),
            None => vec![SAFE_BODY.to_owned()],
        };
        let refused = dialog.refusal.is_some();
        let view = cx.entity().downgrade();
        components::dialog_panel(left, components::DIALOG_WIDTH)
            .track_focus(&dialog.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.close_delete_branch_dialog(window, cx),
                    "enter" => this.submit_delete_branch(cx),
                    "space" => this.toggle_delete_force(cx),
                    _ => {}
                }
            }))
            .child(components::dialog_title(format!(
                "Delete branch {}?",
                dialog.branch
            )))
            .children(body.into_iter().map(|line| {
                if refused {
                    components::dialog_error(line)
                } else {
                    components::dialog_text(line)
                }
            }))
            .children(refused.then(|| {
                // Space and a click tick it.
                components::check_row(
                    "branch-delete-force-check",
                    dialog.confirmed,
                    CONFIRM_FORCE,
                    move |_, cx| {
                        let _ = view.update(cx, super::view::StatusView::toggle_delete_force);
                    },
                )
            }))
            .children(dialog.error.clone().map(components::dialog_error))
            .child(components::dialog_buttons([
                components::action(
                    "branch-delete-cancel",
                    "Cancel",
                    Tone::Quiet,
                    cx.listener(|this, _, window, cx| this.close_delete_branch_dialog(window, cx)),
                ),
                // Waits for the checkbox after Git's refusal, and for an answer while a delete runs.
                components::running_action(
                    "branch-delete-confirm",
                    "Delete branch",
                    "Deleting…",
                    pending,
                    Tone::Destructive,
                    cx.listener(|this, _, _, cx| this.submit_delete_branch(cx)),
                )
                .disabled(!allowed),
            ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unmerged_refusal_is_recognised_and_other_failures_are_not() {
        let refusal = "error: The branch 'wip' is not fully merged.\n\
            If you are sure you want to delete it, run 'git branch -D wip'.";
        assert!(is_unmerged(refusal));
        assert!(!is_unmerged("error: branch 'wip' not found."));
        assert!(!is_unmerged("Cannot delete the checked-out branch main."));
    }

    #[test]
    fn the_safe_delete_needs_no_checkbox_and_the_force_needs_it_ticked() {
        assert!(may_delete(None, false));
        assert!(!may_delete(Some("not fully merged"), false));
        assert!(may_delete(Some("not fully merged"), true));
    }

    #[test]
    fn a_delete_is_tracked_only_while_its_operation_runs() {
        let mut deleting = Deleting::default();
        deleting.start(OperationId(7), "wip".into(), false);
        assert!(deleting.is_pending());
        assert!(!deleting.owns(OperationId(6)));
        assert!(deleting.owns(OperationId(7)));
        deleting.settle(OperationState::Done, None);
        assert_eq!(deleting.take(), Some(Outcome::Deleted("wip".to_owned())));
        assert!(!deleting.is_pending());
        assert_eq!(deleting.take(), None);
    }

    #[test]
    fn a_refused_safe_delete_is_an_unmerged_outcome_with_gits_message() {
        let mut deleting = Deleting::default();
        deleting.start(OperationId(7), "wip".into(), false);
        deleting.settle(
            OperationState::Failed,
            Some("error: The branch 'wip' is not fully merged.".into()),
        );
        assert_eq!(
            deleting.take(),
            Some(Outcome::Unmerged(
                "error: The branch 'wip' is not fully merged.".to_owned()
            ))
        );
    }

    #[test]
    fn a_refused_force_delete_is_a_plain_failure_and_so_is_any_other_refusal() {
        let mut deleting = Deleting::default();
        deleting.start(OperationId(8), "wip".into(), true);
        deleting.settle(
            OperationState::Failed,
            Some("error: The branch 'wip' is not fully merged.".into()),
        );
        assert!(matches!(deleting.take(), Some(Outcome::Failed(_))));

        deleting.start(OperationId(9), "main".into(), false);
        deleting.settle(
            OperationState::Failed,
            Some("Cannot delete the checked-out branch main.".into()),
        );
        assert_eq!(
            deleting.take(),
            Some(Outcome::Failed(
                "Cannot delete the checked-out branch main.".to_owned()
            ))
        );
    }

    #[test]
    fn a_failure_without_a_reason_says_so() {
        let mut deleting = Deleting::default();
        deleting.start(OperationId(4), "wip".into(), false);
        deleting.settle(OperationState::Failed, None);
        assert_eq!(
            deleting.take(),
            Some(Outcome::Failed("The branch was not deleted.".to_owned()))
        );
    }
}
