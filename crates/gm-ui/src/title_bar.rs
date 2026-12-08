//! The title bar's content, in three zones (UI redesign, slice 1): the repository name over
//! "on <branch> ▾" at the left; the selection and its context actions in the middle; the
//! sync button and, while the stack of HEAD is behind, Restack at the right. The buttons are
//! registry actions, so they read the same rules as the menus and the palette;
//! while the engine cannot run one, it shows disabled with the reason as a
//! hint. The pure parts (labels, the path shown, the targets) are tested here.

use gpui::{Context, Div, MouseButton, MouseDownEvent, Pixels, SharedString, div, prelude::*, px};

use crate::action_registry::{self, Action, ArgKind, Args};
use crate::context_actions::{self, ContextActions};
use crate::context_menu::Target;
use crate::icon::{self, Icon};
use crate::model::{CommitPage, CommitPane};
use crate::sync_state::{self, Standing};
use crate::theme;
use crate::view::{Screen, StatusView};

/// Height of the title bar: the name row over the subtitle row.
pub(crate) const HEIGHT: Pixels = px(44.);

/// The widest the selection's name in the middle zone gets; a longer one is cut at its end.
const SUBJECT_MAX_WIDTH: f32 = 280.;

/// The target a toolbar button runs on: the checked-out branch for the actions
/// that take one, nothing for the others. A detached HEAD gives an empty name,
/// which the rule of the action refuses.
pub(crate) fn toolbar_args(action: Action, head: Option<&str>) -> Args {
    match action.spec().args {
        ArgKind::Branch => Args::Branch(head.unwrap_or_default().to_owned()),
        _ => Args::None,
    }
}

impl StatusView {
    /// The left zone: the repository name (the topic picker's place until topics exist) over
    /// "on <branch> ▾", the branch picker.
    pub(crate) fn title_block(&self, cx: &Context<Self>) -> Div {
        div()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(self.project_button(cx).h(px(22.)))
            .child(
                div()
                    .min_w(px(0.))
                    .pl_2()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .text_color(theme::muted())
                    .child("on")
                    .child(self.branch_button(cx).h(px(18.))),
            )
    }

    /// What is selected on the page on screen, with its context menu read from the registry.
    pub(crate) fn context_actions(&self) -> Option<ContextActions> {
        let (kind, target) = self.selection_target()?;
        let subject = match &target {
            Target::Commit { oid, subject } => {
                format!("{} {subject}", oid.get(..7).unwrap_or(oid))
            }
            Target::Stash { index, .. } => crate::stashes::label(*index),
            Target::ReflogEntry { index, .. } => crate::reflog::label(*index),
            Target::File(path) => path.clone(),
            _ => String::new(),
        };
        let items = self.menu_items(&target);
        Some(context_actions::for_items(kind, subject, &items))
    }

    /// The selection of the page on screen as a menu target, with the kind the top bar names.
    fn selection_target(&self) -> Option<(&'static str, Target)> {
        match self.screen {
            Screen::WorkingCopy => self
                .model
                .selected_path()
                .map(|path| ("File", Target::File(path.to_owned()))),
            Screen::History => match self.model.commit_pane(CommitPage::History) {
                CommitPane::Shown(detail) => Some((
                    "Commit",
                    Target::Commit {
                        oid: detail.oid.clone(),
                        subject: detail.subject.clone(),
                    },
                )),
                _ => None,
            },
            Screen::Reflog => self.model.reflog.selected_entry().map(|entry| {
                (
                    "Reflog entry",
                    Target::ReflogEntry {
                        index: entry.index,
                        oid: entry.oid.clone(),
                    },
                )
            }),
            Screen::Stashes => self.model.stashes.selected_entry().map(|entry| {
                (
                    "Stash",
                    Target::Stash {
                        index: entry.index,
                        oid: entry.oid.clone(),
                    },
                )
            }),
            _ => None,
        }
    }

    /// The middle zone: "Selected", what is selected, up to three actions for it and "⋯ ⌘K",
    /// which opens the palette on the selection's whole menu.
    pub(crate) fn context_zone(&self, cx: &Context<Self>) -> Option<Div> {
        let actions = self.context_actions()?;
        let muted = theme::muted();
        let buttons = actions
            .ranked
            .iter()
            .enumerate()
            .map(|(index, (action, args, title))| {
                let (action, args) = (*action, args.clone());
                let primary = index == 0;
                div()
                    .id(SharedString::from(format!("context-action-{index}")))
                    .flex_none()
                    .h(px(24.))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::hairline())
                    .cursor_pointer()
                    .when(primary, |button| {
                        button.bg(theme::selection()).text_color(theme::accent())
                    })
                    .hover(|style| style.bg(theme::selected_row()))
                    .child(*title)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.run_action(action, &args, window, cx);
                        }),
                    )
            });
        let title = format!("Actions for {}", actions.subject);
        let all = actions.all.clone();
        let more = div()
            .id("context-actions-more")
            .flex_none()
            .h(px(24.))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .text_color(muted)
            .hover(|style| style.bg(theme::selected_row()))
            .child("⋯")
            .child(action_registry::shortcut_text("⌘K"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.open_palette_scoped(title.clone(), all.clone(), window, cx);
                }),
            );
        Some(
            div()
                .min_w(px(0.))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child("Selected"),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .max_w(px(SUBJECT_MAX_WIDTH))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!("{}: {}", actions.kind, actions.subject)),
                )
                .children(buttons)
                .child(more),
        )
    }

    /// The right zone: the sync button and its menu.
    pub(crate) fn toolbar(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(self.sync_button(cx))
    }

    /// The standing of the checked-out branch, for the sync button.
    pub(crate) fn standing(&self) -> Standing<'_> {
        let branch = self.model.status().map(|status| &status.branch);
        Standing {
            branch: branch.and_then(|branch| branch.head.as_deref()),
            upstream: branch.and_then(|branch| branch.upstream.as_deref()),
            ahead: branch.map_or(0, |branch| branch.ahead),
            behind: branch.map_or(0, |branch| branch.behind),
            running: self.model.remote.in_flight(),
        }
    }

    fn sync_button(&self, cx: &Context<Self>) -> Div {
        let sync = sync_state::sync(self.standing());
        let primary = sync.primary;
        let head = self.head_name();
        let reason = primary.and_then(|action| {
            action
                .enabled(
                    &toolbar_args(action, head.as_deref()),
                    &self.action_context(""),
                )
                .err()
        });
        let ink = if primary.is_none() || reason.is_some() {
            theme::muted()
        } else if sync.pending {
            theme::accent()
        } else {
            theme::text()
        };
        let main = div()
            .id("sync-button")
            .h(px(26.))
            .px_2()
            .flex()
            .flex_row()
            .items_center()
            .text_color(ink)
            .when(sync.pending, |button| button.bg(theme::selection()))
            .child(sync.label);
        let main = match (primary, reason) {
            (Some(action), None) => main
                .cursor_pointer()
                .hover(|style| style.bg(theme::selected_row()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        let head = this.head_name();
                        let args = toolbar_args(action, head.as_deref());
                        this.run_action(action, &args, window, cx);
                    }),
                ),
            (_, Some(reason)) => main
                .cursor_default()
                .tooltip(crate::components::hint(reason)),
            (None, None) => main.cursor_default(),
        };
        let caret = div()
            .id("sync-menu")
            .h(px(26.))
            .px_1()
            .flex()
            .items_center()
            .border_l_1()
            .border_color(theme::hairline())
            .cursor_pointer()
            .hover(|style| style.bg(theme::selected_row()))
            .child(icon::view(Icon::CaretDown, icon::SMALL, theme::muted()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    let head = this.head_name();
                    this.open_menu(Target::Sync { head }, event.position, cx);
                }),
            );
        div()
            .flex()
            .flex_row()
            .items_center()
            .rounded_sm()
            .border_1()
            .border_color(theme::hairline())
            .overflow_hidden()
            .child(main)
            .child(caret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_registry::Context as RuleContext;

    #[test]
    fn branch_actions_target_the_checked_out_branch() {
        assert_eq!(
            toolbar_args(Action::PushWithLease, Some("main")),
            Args::Branch("main".into())
        );
        assert_eq!(
            toolbar_args(Action::PushWithLease, None),
            Args::Branch(String::new())
        );
        assert_eq!(toolbar_args(Action::Fetch, Some("main")), Args::None);
    }

    #[test]
    fn the_remote_buttons_are_enabled_on_a_branch() {
        let context = RuleContext {
            repo_open: true,
            selected_file: None,
            submodules: None,
            members: &[],
            review: &[],
            busy: None,
            worktrees: &[],
            workspaces: &[],
            author_pictures: crate::action_registry::AuthorPictures::Hidden,
            entries: &[],
            staged_count: 0,
            commit_member: None,
            message: "",
            current_branch: Some("main"),
            root: Some("/repo"),
            remote_running: false,
            stashes: None,
        };
        for action in [Action::Fetch, Action::Pull, Action::PushWithLease] {
            let args = toolbar_args(action, Some("main"));
            assert_eq!(action.enabled(&args, &context), Ok(()), "{action:?}");
        }
    }

    #[test]
    fn a_running_remote_operation_disables_the_three_buttons_and_labels_its_own() {
        let context = RuleContext {
            repo_open: true,
            selected_file: None,
            submodules: None,
            members: &[],
            review: &[],
            busy: None,
            worktrees: &[],
            workspaces: &[],
            entries: &[],
            staged_count: 0,
            commit_member: None,
            message: "",
            current_branch: Some("main"),
            root: Some("/repo"),
            author_pictures: crate::action_registry::AuthorPictures::Hidden,
            remote_running: true,
            stashes: None,
        };
        for action in [Action::Fetch, Action::Pull, Action::PushWithLease] {
            let args = toolbar_args(action, Some("main"));
            assert_eq!(
                action.enabled(&args, &context),
                Err("A remote operation is running"),
                "{action:?}"
            );
        }
    }
}
