//! The title bar (v2): the repository over its branch, with "↑N" while commits wait to be
//! pushed, at the left; the search that opens the palette in the middle. Push, Pull and
//! Fetch live in the palette and the branch menu, not in the bar. The pure parts (the
//! targets of the remote actions) are tested here.

use gpui::{Context, Div, MouseButton, MouseDownEvent, Pixels, div, prelude::*, px};

use crate::icon::{self, Icon};
use crate::sync_state::Standing;
use crate::theme;
use crate::view::StatusView;

/// Height of the title bar.
pub(crate) const HEIGHT: Pixels = px(40.);
/// The width of the left block, matched on the right so the search stays centred.
const SIDE_WIDTH: f32 = 360.;
/// The width of the search.
const SEARCH_WIDTH: f32 = 400.;

impl StatusView {
    /// The left block: the repository name (the project menu) over the branch (the branch
    /// menu), with "↑N" when N commits are not pushed yet.
    pub(crate) fn title_block(&self, cx: &Context<Self>) -> Div {
        let ahead = self.model.status().map_or(0, |status| status.branch.ahead);
        div()
            .w(px(SIDE_WIDTH))
            .min_w(px(0.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(self.project_button(cx).h(px(24.)))
            .child(
                div()
                    .h(px(24.))
                    .min_w(px(0.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .px_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme::hairline_strong())
                    .child(self.branch_button(cx).h(px(22.)))
                    .children((ahead > 0).then(|| {
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .text_xs()
                            .text_color(theme::accent())
                            .child(icon::view(Icon::ArrowUp, px(11.), theme::accent()))
                            .child(ahead.to_string())
                    })),
            )
    }

    /// The middle: one search, centred, that opens the palette.
    pub(crate) fn search_pill(cx: &Context<Self>) -> Div {
        let muted = theme::muted();
        div().flex_1().flex().justify_center().child(
            div()
                .id("title-search")
                .w(px(SEARCH_WIDTH))
                .h(px(24.))
                .px(px(8.))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .border_1()
                .border_color(theme::hairline_strong())
                .bg(theme::editor())
                .text_color(muted)
                .cursor_pointer()
                .hover(|style| style.bg(theme::hairline()))
                .child(icon::view(Icon::MagnifyingGlass, icon::SMALL, muted))
                .child(div().flex_1().child("Search or run an action"))
                .child(crate::components::keys("⌘K"))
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
    pub(crate) fn title_end(loading: &'static str) -> Div {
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
