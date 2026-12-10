//! The Review panel beside the diff on the Changes page (docs/guide/review.md, "Agent
//! reviewers"): the verdict of each agent reviewer on the branch's change, worst first, marked
//! when the change moved on since; then the comments that are not resolved, the findings with the
//! highest severity first, each opening its file's diff. The window never starts an agent: the
//! person asks their coding agent to run the reviewers. The rules are `gm_view::review_panel`'s.

use gm_schema::{PlacedThread, ReviewPlacement, Severity, VerdictStatus};
use gm_view::review_panel::{self, VerdictRow};
use gpui::{
    ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, MouseDownEvent, Stateful, div,
    prelude::*, px,
};

use crate::action_registry::{Action, Args, Context as ActionContext};
use crate::components;
use crate::theme;
use crate::view::StatusView;

/// The panel's width.
const PANEL_WIDTH: f32 = 320.;

/// The colour of a verdict: red for a risk, amber for attention, green for a pass.
fn status_colour(status: VerdictStatus) -> Hsla {
    match status {
        VerdictStatus::Risk => theme::removed_fg(),
        VerdictStatus::Attention => theme::warn_fg(),
        VerdictStatus::Pass => theme::added_fg(),
    }
}

fn status_background(status: VerdictStatus) -> Hsla {
    match status {
        VerdictStatus::Risk => theme::removed_bg(),
        VerdictStatus::Attention => theme::warn_bg(),
        VerdictStatus::Pass => theme::added_bg(),
    }
}

/// The text and background colours of a severity's tag.
pub(crate) fn severity_colours(severity: Severity) -> (Hsla, Hsla) {
    match severity {
        Severity::High => (theme::removed_fg(), theme::removed_bg()),
        Severity::Medium => (theme::warn_fg(), theme::warn_bg()),
        Severity::Low => (theme::muted(), theme::ground()),
    }
}

/// A small round mark in `colour`.
fn mark(colour: Hsla) -> Div {
    div().flex_none().size(px(8.)).rounded_full().bg(colour)
}

/// A severity's tag, such as "High".
pub(crate) fn severity_tag(severity: Severity) -> Div {
    let (fg, bg) = severity_colours(severity);
    components::tag(review_panel::severity_label(severity), fg, bg)
}

impl StatusView {
    /// The verdicts on the branch checked out, worst first.
    pub(crate) fn verdict_rows(&self) -> Vec<VerdictRow<'_>> {
        let Some(branch) = self.model.status().and_then(|s| s.branch.head.as_deref()) else {
            return Vec::new();
        };
        let agents = self.model.review.agents();
        review_panel::verdict_rows(
            &agents.verdicts,
            &agents.reviewers,
            agents.snapshot.as_ref(),
            branch,
        )
    }

    /// Whether the branch's review has something for the panel: a verdict or an open finding.
    pub(crate) fn review_panel_has_content(&self) -> bool {
        let threads = self.review_threads();
        review_panel::has_content(&self.verdict_rows(), &review_panel::open_comments(&threads))
    }

    /// Whether the panel shows beside the diff.
    pub(crate) fn review_panel_shown(&self) -> bool {
        !self.review_notes.panel_hidden && self.review_panel_has_content()
    }

    /// The header's link to the panel: what the reviewers said, or how many findings are open;
    /// a click shows or hides the panel. `None` when there is nothing to show.
    pub(crate) fn review_panel_link(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let rows = self.verdict_rows();
        let threads = self.review_threads();
        let open = review_panel::open_comments(&threads);
        if !review_panel::has_content(&rows, &open) {
            return None;
        }
        let findings = open.iter().filter(|p| p.thread.severity.is_some()).count();
        let detail = review_panel::tally(&rows).unwrap_or_else(|| match findings {
            1 => "1 finding".to_owned(),
            n => format!("{n} findings"),
        });
        let colour = review_panel::worst(&rows).map_or_else(theme::accent, status_colour);
        let shown = !self.review_notes.panel_hidden;
        Some(
            div()
                .id("changes-review-panel")
                .flex_none()
                .h(px(32.))
                .px_3()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .rounded(px(16.))
                .cursor_pointer()
                .bg(if shown {
                    theme::selected_row()
                } else {
                    theme::ground()
                })
                .hover(|pill| pill.bg(theme::selected_row()))
                .child(mark(colour))
                .child(div().font_weight(FontWeight::MEDIUM).child("Review"))
                .child(div().text_color(theme::muted()).child(detail))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.review_notes.panel_hidden = !this.review_notes.panel_hidden;
                    cx.notify();
                })),
        )
    }

    /// The panel: its title, the verdicts, then the open comments.
    pub(crate) fn review_panel(&self, cx: &Context<Self>) -> Div {
        let rows = self.verdict_rows();
        let threads = self.review_threads();
        let open = review_panel::open_comments(&threads);
        let worst = review_panel::worst(&rows);
        let title = div()
            .flex_none()
            .h(px(48.))
            .px_4()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Review"))
            .children(worst.map(|status| {
                components::tag(
                    status.label(),
                    status_colour(status),
                    status_background(status),
                )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .id("review-panel-close")
                    .flex_none()
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(theme::muted())
                    .hover(|close| close.bg(theme::selected_row()))
                    .child("×")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            this.review_notes.panel_hidden = true;
                            cx.notify();
                        }),
                    ),
            );
        let verdicts = (!rows.is_empty()).then(|| {
            div()
                .px_3()
                .pb_2()
                .flex()
                .flex_col()
                .gap_2()
                .children(rows.iter().map(verdict_card))
        });
        let ctx = self.action_context("");
        let bulk = outdated_row(review_panel::outdated_open(&open).len(), &ctx, cx);
        let comments = (!open.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .child(components::section_heading(
                    "Open comments",
                    open.len().to_string(),
                ))
                .children(bulk)
                .child(
                    div()
                        .px_2()
                        .pb_3()
                        .flex()
                        .flex_col()
                        .children(open.iter().map(|placed| comment_row(placed, &ctx, cx))),
                )
        });
        div()
            .flex_none()
            .w(px(PANEL_WIDTH))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(theme::hairline())
            .child(title)
            .child(
                div()
                    .id("review-panel")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .children(verdicts)
                    .children(comments),
            )
    }
}

/// One reviewer's verdict: its mark, title and status, "outdated" when the change moved on, and
/// its summary.
fn verdict_card(row: &VerdictRow<'_>) -> Div {
    let status = row.verdict.status;
    let colour = status_colour(status);
    div()
        .p_3()
        .flex()
        .flex_col()
        .gap_1()
        .rounded_md()
        .bg(theme::ground())
        .when(!row.current, |card| card.opacity(0.6))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(mark(colour))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.title.clone()),
                )
                .when(!row.current, |line| {
                    line.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(theme::muted())
                            .child("outdated"),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(colour)
                        .child(status.label()),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(row.verdict.summary.clone()),
        )
}

/// Under the heading of the open comments, when some are outdated: how many, and the button that
/// resolves them all. `None` when none is.
fn outdated_row(outdated: usize, ctx: &ActionContext<'_>, cx: &Context<StatusView>) -> Option<Div> {
    (outdated > 0).then(|| {
        div()
            .px_4()
            .pb_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_xs()
                    .text_color(theme::muted())
                    .child(match outdated {
                        1 => "1 is outdated: its lines are gone.".to_owned(),
                        n => format!("{n} are outdated: their lines are gone."),
                    }),
            )
            .child(run_button(
                Action::ResolveOutdatedComments,
                "review-panel-resolve-outdated",
                "Resolve outdated",
                Args::None,
                ctx,
                cx,
            ))
    })
}

/// A small outlined button that runs `action` on `target`, muted with the reason as its tooltip
/// when the action is refused. Its click stays on the button: the row under it does not open.
fn run_button(
    action: Action,
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    target: Args,
    ctx: &ActionContext<'_>,
    cx: &Context<StatusView>,
) -> gpui::component::button::Button {
    let refusal = action.enabled(&target, ctx).err();
    let colour = if refusal.is_some() {
        theme::muted()
    } else {
        theme::text()
    };
    let button = components::inline_action(id, label, colour).on_click(cx.listener(
        move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.run_action(action, &target, window, cx);
        },
    ));
    match refusal {
        None => button,
        Some(reason) => button.tooltip(reason),
    }
}

/// One open comment: its severity, where it is (or "Outdated" when its lines are gone), its
/// first line and Resolve; a click elsewhere on the row opens its diff.
fn comment_row(
    placed: &PlacedThread,
    ctx: &ActionContext<'_>,
    cx: &Context<StatusView>,
) -> Stateful<Div> {
    let thread = &placed.thread;
    let line = match placed.placement {
        ReviewPlacement::At { start, .. } | ReviewPlacement::Changed { start, .. } => {
            format!(":{start}")
        }
        ReviewPlacement::Outdated => String::new(),
    };
    let file = thread
        .anchor
        .path
        .rsplit('/')
        .next()
        .unwrap_or(&thread.anchor.path);
    let path = thread.anchor.path.clone();
    let index = usize::try_from(thread.id).unwrap_or(usize::MAX);
    let outdated = review_panel::is_outdated(placed);
    div()
        .id(("review-panel-comment", index))
        .px_2()
        .py_1p5()
        .flex()
        .flex_col()
        .gap_0p5()
        .rounded_md()
        .cursor_pointer()
        .hover(|row| row.bg(theme::selected_row()))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .children(thread.severity.map(severity_tag))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(theme::code_font())
                        .text_xs()
                        .child(format!("{file}{line}")),
                )
                .when(outdated, |line| {
                    line.child(components::tag("Outdated", theme::muted(), theme::ground()))
                })
                .child(run_button(
                    Action::ResolveComment,
                    ("review-panel-resolve", index),
                    "Resolve",
                    Args::Thread(thread.id),
                    ctx,
                    cx,
                )),
        )
        .child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_xs()
                .text_color(theme::muted())
                .child(review_panel::first_line(&thread.body).to_owned()),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.show_note_in_diff(&path, window, cx);
        }))
}
