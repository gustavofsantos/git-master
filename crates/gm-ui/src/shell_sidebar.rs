//! The sidebar at the window's left (v2): the pages of the repository, one row each. Changes,
//! History and Code at the top; REPOSITORY with Branches, Worktrees and Workspaces; HISTORY
//! TOOLS with Stashes and Reflog. Each row shows its count when it has one. The lists
//! themselves live on their pages (`shell_pages`).

use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful,
    Subscription, Window, div, prelude::*, px,
};

use crate::action_registry::Args;
use crate::icon::{self, Icon};
use crate::resize::{self, SIDEBAR};
use crate::resize_handle::{self, Edge};
use crate::sidebar_nav::{self, Footer, Page, Repo};
use crate::text_area::{TextArea, TextAreaEvent};
use crate::theme;
use crate::view::StatusView;

/// A row of the sidebar.
const ROW_HEIGHT: f32 = 24.;

impl StatusView {
    /// The sidebar at `width`. Its right edge is the strip that resizes it.
    pub(crate) fn sidebar(&self, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let width_strip = resize_handle::handle(
            "sidebar-resize",
            Edge::Right,
            width,
            SIDEBAR,
            |this: &mut StatusView, width, _| this.sidebar_width = width,
            |this: &mut StatusView, _| this.sidebar_width = resize::SIDEBAR_DEFAULT,
            cx,
        );
        div()
            .id("sidebar-column")
            .relative()
            .w(px(width))
            .flex_none()
            .h_full()
            .min_h(px(0.))
            .px(px(6.))
            .py_2()
            .flex()
            .flex_col()
            .gap_0p5()
            .overflow_y_scroll()
            .bg(theme::ground())
            .child(self.page_items(cx))
            .child(group_title("Repository"))
            .child(self.repo_items(cx))
            .child(group_title("History tools"))
            .child(self.footer_items(cx))
            .child(width_strip)
    }

    /// The pages at the top: Changes, History, Code and, on a workspace, Members, each with its
    /// count when it has one.
    fn page_items(&self, cx: &mut Context<Self>) -> Div {
        let current = Page::of(self.screen);
        let members = self.model.member_statuses().len();
        let counts = sidebar_nav::Counts {
            changed: self.model.entry_count(),
            members,
        };
        div().flex_none().flex().flex_col().gap_0p5().children(
            Page::ALL
                .into_iter()
                .filter(move |page| page.listed(members > 0))
                .map(|page| {
                    item_row(page.label(), current == Some(page))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                match page.action() {
                                    Some(action) => {
                                        this.run_action(action, &Args::None, window, cx);
                                    }
                                    None => this.show_working_copy(cx),
                                }
                            }),
                        )
                        .children(sidebar_nav::badge(page, counts).map(count))
                }),
        )
    }

    /// REPOSITORY: Branches, Worktrees and Workspaces, with their counts.
    fn repo_items(&self, cx: &mut Context<Self>) -> Div {
        let current = Repo::of(self.screen);
        let ctx = self.action_context("");
        let local = self
            .model
            .branches
            .known()
            .iter()
            .filter(|branch| !branch.is_remote)
            .count();
        let worktrees = self.model.worktrees.len();
        let workspaces = self.model.workspaces.workspaces().len();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .children(Repo::ALL.into_iter().map(|repo| {
                let action = repo.action();
                let row = item_row(repo.label(), current == Some(repo));
                let row = match action.enabled(&Args::None, &ctx) {
                    Ok(()) => row.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.run_action(action, &Args::None, window, cx);
                        }),
                    ),
                    Err(reason) => row
                        .text_color(theme::faint())
                        .tooltip(crate::components::hint(reason)),
                };
                let shown = match repo {
                    Repo::Branches => local,
                    Repo::Worktrees => worktrees,
                    Repo::Workspaces => workspaces,
                };
                row.children((shown > 0).then(|| count(shown.to_string())))
            }))
    }

    /// HISTORY TOOLS: Stashes and Reflog.
    fn footer_items(&self, cx: &mut Context<Self>) -> Div {
        let current = Footer::of(self.screen);
        let ctx = self.action_context("");
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .children(Footer::ALL.into_iter().map(|entry| {
                let action = entry.action();
                let row = item_row(entry.label(), current == Some(entry));
                let row = match action.enabled(&Args::None, &ctx) {
                    Ok(()) => row.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.run_action(action, &Args::None, window, cx);
                        }),
                    ),
                    Err(reason) => row
                        .text_color(theme::faint())
                        .tooltip(crate::components::hint(reason)),
                };
                let stashes = (entry == Footer::Stashes)
                    .then(|| self.model.stashes.count())
                    .flatten()
                    .map(|shown| count(shown.to_string()));
                row.children(stashes)
            }))
    }

    /// Asks the engine for the workspaces under the root: when the window starts, when the
    /// Workspaces page opens, and after a workspace is created or removed.
    pub(crate) fn request_workspaces(&mut self) {
        let id = self
            .engine
            .dispatch(gm_schema::CommandKind::ListWorkspaces { root: None });
        self.model.workspaces.request(id);
    }

    /// The Branches page's filter changed. Only its first line counts; the list follows it.
    fn on_sidebar_filter_changed(&mut self, input: &Entity<TextArea>, cx: &mut Context<Self>) {
        let text = input.read(cx).text().to_owned();
        if text.contains('\n') {
            // The input is one line; a line break is not part of a query.
            let first = text.lines().next().unwrap_or("").to_owned();
            input.update(cx, |area, cx| area.set_text(&first, cx));
            return;
        }
        // The caret blinks by notifying the area; redraw only on a real change.
        if text == self.sidebar_filter.query() {
            return;
        }
        self.sidebar_filter.set_query(&text);
        cx.notify();
    }

    /// Escape clears the query. The list stays as it is with nothing typed.
    fn on_sidebar_filter_event(&mut self, event: TextAreaEvent, cx: &mut Context<Self>) {
        if event == TextAreaEvent::Cancel {
            self.sidebar_input.update(cx, TextArea::clear);
        }
    }
}

/// The subscriptions of the Branches page's filter: its text and Esc.
pub(crate) fn subscriptions(
    input: &Entity<TextArea>,
    window: &mut Window,
    cx: &mut Context<StatusView>,
) -> Vec<Subscription> {
    vec![
        cx.observe(input, |this, input, cx| {
            this.on_sidebar_filter_changed(&input, cx);
        }),
        cx.subscribe_in(
            input,
            window,
            |this, _, event: &TextAreaEvent, _window, cx| {
                this.on_sidebar_filter_event(*event, cx);
            },
        ),
    ]
}

/// A count at the end of a row, muted.
fn count(text: String) -> Div {
    div().flex_none().text_color(theme::muted()).child(text)
}

/// The title of a group of rows, in small capitals.
fn group_title(text: &'static str) -> Div {
    div()
        .flex_none()
        .h(px(30.))
        .px_3()
        .pb(px(6.))
        .flex()
        .items_end()
        .text_xs()
        .text_color(theme::muted())
        .child(text.to_uppercase())
}

/// The Phosphor icon of a sidebar row.
fn icon_for(label: &str) -> Icon {
    match label {
        "Changes" => Icon::GitDiff,
        "History" => Icon::History,
        "Code" => Icon::Code,
        "Branches" => Icon::GitBranch,
        "Worktrees" => Icon::TreeStructure,
        "Workspaces" => Icon::SquaresFour,
        "Stashes" => Icon::Archive,
        "Reflog" => Icon::Reflog,
        "Members" => Icon::SquaresFour,
        _ => Icon::Gear,
    }
}

/// One row; `selected` is the page being shown.
fn item_row(label: &'static str, selected: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(label))
        .flex_none()
        .h(px(ROW_HEIGHT))
        .px_3()
        .gap_2()
        .flex()
        .flex_row()
        .items_center()
        .rounded(px(3.))
        .when(selected, |this| {
            this.bg(theme::selected_row())
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!selected, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(theme::panel()))
        })
        .child(icon::view(
            icon_for(label),
            icon::SMALL,
            if selected {
                theme::text()
            } else {
                theme::muted()
            },
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
}
