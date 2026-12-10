//! The Changes page (v2): its header, then the left column and the diff beside it.
//!
//! The header holds the page title, the scope pill ("against main ▾") with its menu, the counts,
//! the link to the next open comment, the Unified/Split switch and the ⋯ button. The ⋯ button
//! opens the palette scoped to the page's other actions: everything that is not the page's one
//! primary action lives there or in the palette.

use gpui::{
    ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Window, deferred, div,
    prelude::*, px,
};

use crate::action_registry::{Action, Args};
use crate::compare::{self, ChangesTab};
use crate::components;
use crate::diff_rows::Layout;
use crate::icon::Icon;
use crate::theme;
use crate::view::StatusView;

/// The page header's height.
const HEADER_HEIGHT: f32 = 40.;
/// The scope menu's width.
const SCOPE_MENU_WIDTH: f32 = 280.;

impl StatusView {
    /// The Changes page: the header over the left column and the diff.
    pub(crate) fn changes_page(
        &self,
        left_width: f32,
        commit_height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(self.changes_header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_row()
                    .child(self.left_column(left_width, commit_height, cx))
                    .child(self.changes_right(cx)),
            )
    }

    /// What the right of the page shows: the Review comments, the read-only diff of a committed
    /// file, or the diff of the uncommitted file selected; beside a diff of the branch, the
    /// Review panel when the agent reviewers said something or a finding is open.
    fn changes_right(&self, cx: &mut Context<Self>) -> Div {
        let area = self.changes_diff_area(cx);
        let beside = matches!(
            self.model.compare.tab,
            ChangesTab::Branch | ChangesTab::Uncommitted
        ) && self.review_panel_shown();
        if !beside {
            return area;
        }
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_row()
            .child(area)
            .child(self.review_panel(cx))
    }

    fn changes_diff_area(&self, cx: &mut Context<Self>) -> Div {
        match self.model.compare.tab {
            ChangesTab::Review => self.review_notes_area(cx),
            ChangesTab::Compare => self.compare_diff_area(cx),
            ChangesTab::Branch if self.model.compare_stack.is_open() => self.compare_diff_area(cx),
            ChangesTab::Branch | ChangesTab::Uncommitted => {
                div().flex_1().min_w(px(0.)).min_h(px(0.)).child(
                    if self.model.selected_submodule().is_some() {
                        self.submodule_pane(cx).into_any_element()
                    } else {
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .child(div().flex_1().min_h(px(0.)).child(self.diff_pane.clone()))
                            .children(self.review_box_panel(cx))
                            .into_any_element()
                    },
                )
            }
        }
    }

    /// The header: title, scope, counts on the left; next comment, Unified/Split and ⋯ on the
    /// right.
    fn changes_header(&self, cx: &mut Context<Self>) -> Div {
        let unresolved = self.review_unresolved();
        let layout = usize::from(self.settings.diff_layout == Layout::Split);
        let view = cx.entity().downgrade();
        let next = (unresolved > 0).then(|| {
            components::quiet_link(
                "changes-next-comment",
                format!("Next of {unresolved} open comments"),
                cx.listener(|this, _: &ClickEvent, window, cx| this.next_open_comment(window, cx)),
            )
        });
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .px_3()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Changes"),
            )
            .child(self.scope_control(cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(theme::muted())
                    .child(self.changes_counts()),
            )
            .children(self.review_panel_link(cx))
            .children(next)
            .child(div().flex_none().child(components::segmented(
                "changes-layout",
                &["Unified", "Split"],
                layout,
                move |index, _, cx| {
                    let layout = if index == 0 {
                        Layout::Unified
                    } else {
                        Layout::Split
                    };
                    let _ = view.update(cx, |this, cx| this.choose_diff_layout(layout, cx));
                },
            )))
            .child(components::action_button(
                "changes-copy-review",
                Icon::Copy,
                "Copy Review",
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::CopyReview, &Args::None, window, cx);
                }),
            ))
            .child(components::action_button(
                "changes-compare",
                Icon::GitDiff,
                "Compare…",
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::CompareRevisions, &Args::None, window, cx);
                }),
            ))
            .child(components::action_button(
                "changes-stash",
                Icon::Archive,
                "Stash…",
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.run_action(Action::NewStash, &Args::None, window, cx);
                }),
            ))
    }

    /// "8 files committed · 3 uncommitted", or what the scope shows.
    fn changes_counts(&self) -> String {
        let committed = match self.model.compare.tab {
            ChangesTab::Branch => self
                .model
                .compare
                .branch_view
                .range()
                .map(|range| range.files.len() + range.more_files),
            _ => None,
        };
        compare::page_counts(committed, self.model.entry_count())
    }

    /// The scope pill and, while it is open, its menu under it.
    fn scope_control(&self, cx: &mut Context<Self>) -> Div {
        let shown_from = self
            .model
            .compare
            .branch_view
            .range()
            .map(|range| range.from_name.as_str());
        let base = compare::base_label(self.model.compare.base.as_deref(), shown_from);
        let label = compare::scope_label(self.model.compare.tab, &base);
        let pill = components::scope_pill("changes-scope", label).on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, _, cx| this.toggle_base_picker(cx)),
        );
        div()
            .relative()
            .flex_none()
            .child(pill)
            .children(self.model.compare.base_open.then(|| {
                deferred(
                    div()
                        .id("changes-scope-menu")
                        .absolute()
                        .top(px(36.))
                        .left_0()
                        .w(px(SCOPE_MENU_WIDTH))
                        .py_1()
                        .flex()
                        .flex_col()
                        .rounded_md()
                        .border_1()
                        .border_color(theme::hairline_strong())
                        .bg(theme::panel())
                        .shadow_md()
                        .occlude()
                        .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            if this.model.compare.base_open {
                                this.toggle_base_picker(cx);
                            }
                        }))
                        .child(scope_row(
                            "scope-uncommitted",
                            "Only uncommitted",
                            self.model.compare.tab == ChangesTab::Uncommitted,
                            ChangesTab::Uncommitted,
                            cx,
                        ))
                        .child(scope_row(
                            "scope-compare",
                            "Compare two revisions…",
                            self.model.compare.tab == ChangesTab::Compare,
                            ChangesTab::Compare,
                            cx,
                        ))
                        .child(
                            div()
                                .px_3()
                                .pt_2()
                                .pb_1()
                                .text_xs()
                                .text_color(theme::muted())
                                .child("AGAINST"),
                        )
                        .child(self.base_picker_list(cx)),
                )
                .with_priority(1)
            }))
    }

    /// Picks one of the scope menu's fixed choices.
    fn choose_scope(&mut self, tab: ChangesTab, cx: &mut Context<Self>) {
        self.model.compare.base_open = false;
        self.show_changes_tab(tab, cx);
    }

    /// Unified or Split, for every diff, saved.
    pub(crate) fn choose_diff_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.diff_pane
            .update(cx, |pane, cx| pane.set_layout(layout, cx));
        self.commit_diff_pane
            .update(cx, |pane, cx| pane.set_layout(layout, cx));
        self.compare_diff_pane
            .update(cx, |pane, cx| pane.set_layout(layout, cx));
        self.save_layout(layout, cx);
        cx.notify();
    }

    /// Shows the next comment that is not resolved, in its diff, going round the list.
    fn next_open_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open: Vec<String> = self
            .review_threads()
            .into_iter()
            .filter(|placed| gm_view::review_notes::NotesFilter::Unresolved.keeps(placed))
            .map(|placed| placed.thread.anchor.path.clone())
            .collect();
        let Some(index) = self.review_notes.next_comment(open.len()) else {
            return;
        };
        if let Some(path) = open.get(index).cloned() {
            self.show_note_in_diff(&path, window, cx);
        }
    }
}


/// One fixed row of the scope menu.
fn scope_row(
    id: &'static str,
    label: &'static str,
    selected: bool,
    tab: ChangesTab,
    cx: &mut Context<StatusView>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(26.))
        .px_3()
        .flex()
        .items_center()
        .cursor_pointer()
        .hover(|style| style.bg(theme::selected_row()))
        .when(selected, |row| row.bg(theme::selected_row()))
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.choose_scope(tab, cx);
            }),
        )
}
