//! The title bar (v2): the repository over its branch, with "↑N" while commits wait to be
//! pushed, at the left; the search that opens the palette in the middle. Push, Pull and
//! Fetch live in the palette and the branch menu, not in the bar. The pure parts (the
//! targets of the remote actions) are tested here.

use gpui::{Context, Div, MouseButton, MouseDownEvent, Pixels, div, prelude::*, px};

use crate::action_registry::{self, Action, ArgKind, Args};
use crate::icon::{self, Icon};
use crate::sync_state::Standing;
use crate::theme;
use crate::view::StatusView;

/// Height of the title bar.
pub(crate) const HEIGHT: Pixels = px(52.);
/// The width of the left block, matched on the right so the search stays centred.
const SIDE_WIDTH: f32 = 240.;
/// The width of the search.
const SEARCH_WIDTH: f32 = 480.;

/// The target a remote action runs on: the checked-out branch for the actions
/// that take one, nothing for the others. A detached HEAD gives an empty name,
/// which the rule of the action refuses.
pub(crate) fn toolbar_args(action: Action, head: Option<&str>) -> Args {
    match action.spec().args {
        ArgKind::Branch => Args::Branch(head.unwrap_or_default().to_owned()),
        _ => Args::None,
    }
}

impl StatusView {
    /// The left block: the repository name (the project menu) over the branch (the branch
    /// menu), with "↑N" when N commits are not pushed yet.
    pub(crate) fn title_block(&self, cx: &Context<Self>) -> Div {
        let ahead = self
            .model
            .status()
            .map_or(0, |status| status.branch.ahead);
        div()
            .w(px(SIDE_WIDTH))
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(self.project_button(cx).h(px(22.)))
            .child(
                div()
                    .min_w(px(0.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(self.branch_button(cx).h(px(20.)))
                    .children((ahead > 0).then(|| {
                        div()
                            .flex_none()
                            .text_color(theme::accent())
                            .child(format!("↑{ahead}"))
                    })),
            )
    }

    /// The middle: one search, centred, that opens the palette.
    pub(crate) fn search_pill(&self, cx: &Context<Self>) -> Div {
        let muted = theme::muted();
        div().flex_1().flex().justify_center().child(
            div()
                .id("title-search")
                .w(px(SEARCH_WIDTH))
                .h(px(34.))
                .px_3()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .rounded_lg()
                .bg(theme::panel())
                .text_color(muted)
                .cursor_pointer()
                .hover(|style| style.bg(theme::selected_row()))
                .child(icon::view(Icon::MagnifyingGlass, icon::SIZE, muted))
                .child(div().flex_1().child("Search or run an action"))
                .child(action_registry::shortcut_text("⌘K"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.toggle_palette(window, cx);
                    }),
                ),
        )
    }

    /// The right block: as wide as the left, so the search is centred; it shows the
    /// loading state.
    pub(crate) fn title_end(&self, loading: &'static str) -> Div {
        div()
            .w(px(SIDE_WIDTH))
            .flex()
            .justify_end()
            .text_xs()
            .text_color(theme::muted())
            .child(loading)
    }

    /// The standing of the checked-out branch, for the background fetch.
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
