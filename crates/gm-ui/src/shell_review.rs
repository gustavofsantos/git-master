//! The comment box under a diff (diff-and-staging.md, "Review comments"): it writes a review
//! comment on lines of the working tree, a reply, or the reason a comment opens again. It stays
//! open while the engine writes, and shows the engine's refusal in place.

use gpui::{
    App, Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Stateful, Subscription,
    Window, actions, div, prelude::*, px,
};

use std::collections::HashSet;

use gm_schema::{Event, OperationId, OperationState};

use crate::diff_pane::ReviewScope;
use crate::review::Purpose;
use crate::text_area::{TextArea, TextAreaEvent};
use crate::theme;
use crate::view::StatusView;

actions!(gitmaster_review, [SendReviewComment]);

/// The key context of the box: its send key works only while the box has the keyboard.
const KEY_CONTEXT: &str = "ReviewBox";

/// The lines of the code a new comment quotes above the box; the rest are counted.
const QUOTE_LINES: usize = 3;

/// The box while it is open.
pub(crate) struct ReviewBox {
    pub(crate) purpose: Purpose,
    area: Entity<TextArea>,
    /// The write in flight: the box closes when it is done, and shows why when it fails.
    sending: Option<OperationId>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

/// Registers the box's send key. Call once at startup.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([crate::key_binding::bind(
        "secondary-enter",
        SendReviewComment,
        Some(KEY_CONTEXT),
    )]);
}

impl StatusView {
    /// Opens the box for `purpose`, empty, with the keyboard in it. A box already open is
    /// replaced, unless it is sending.
    pub(crate) fn open_review_composer(
        &mut self,
        purpose: Purpose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .review_box
            .as_ref()
            .is_some_and(|open| open.sending.is_some())
        {
            self.notify_user("Wait for the comment to be written.", cx);
            return;
        }
        let area = cx.new(|cx| TextArea::new(purpose.placeholder(), cx).with_lines(3, 8));
        let subscriptions = vec![cx.subscribe_in(
            &area,
            window,
            |this, _, event: &TextAreaEvent, window, cx| {
                if *event == TextAreaEvent::Cancel {
                    this.close_review_composer(window, cx);
                }
            },
        )];
        self.review_box = Some(ReviewBox {
            purpose,
            area: area.clone(),
            sending: None,
            error: None,
            _subscriptions: subscriptions,
        });
        area.update(cx, |area, cx| area.focus(window, cx));
        cx.notify();
    }

    /// Closes the box and gives the keyboard back to the diff it was opened from.
    pub(crate) fn close_review_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_box.take().is_some() {
            self.focus_shown_diff(window, cx);
        }
        cx.notify();
    }

    /// The send key and the button: writes the text through the engine.
    pub(crate) fn send_review_comment(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.review_box.as_mut() else {
            return;
        };
        if open.sending.is_some() {
            return;
        }
        let text = open.area.read(cx).text().to_owned();
        match open.purpose.command(&text) {
            Ok(kind) => {
                open.error = None;
                open.sending = Some(self.engine.dispatch(kind));
            }
            Err(reason) => open.error = Some(reason.to_owned()),
        }
        cx.notify();
    }

    /// Follows the box's write: done closes it, a failure stays in it with the reason.
    pub(crate) fn settle_review_box(
        &mut self,
        event: &Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settle_review_message(event);
        let Event::OperationChanged {
            id, state, detail, ..
        } = event
        else {
            return;
        };
        let Some(open) = self.review_box.as_mut() else {
            return;
        };
        if open.sending != Some(*id) || !state.is_terminal() {
            return;
        }
        open.sending = None;
        if *state == OperationState::Done {
            self.close_review_composer(window, cx);
        } else {
            open.error = Some(
                detail
                    .clone()
                    .unwrap_or_else(|| "The comment was not written.".to_owned()),
            );
            cx.notify();
        }
    }

    /// Gives the panes of the Changes page the threads and the lines they may show them on: the
    /// Working Copy's diff, and the Branch or Compare diff when it ends at `HEAD`, on the files
    /// that have no change in the working tree. Each pane lays its rows out again only when
    /// either changed.
    pub(crate) fn sync_review(&mut self, cx: &mut Context<Self>) {
        let scope = self.compare_review_scope();
        let threads = self.model.review.threads();
        self.diff_pane.update(cx, |pane, cx| {
            pane.set_review(threads, ReviewScope::Working, cx);
        });
        self.compare_diff_pane.update(cx, |pane, cx| {
            pane.set_review(threads, scope, cx);
        });
        self.fill_review_message(cx);
    }

    /// The lines of the Branch or Compare diff that are the working tree's: none unless the
    /// diff ends at `HEAD`, and then those of the files with no change since.
    fn compare_review_scope(&self) -> ReviewScope {
        let Some(status) = self.model.status() else {
            return ReviewScope::Off;
        };
        let Some(range) = self
            .model
            .compare
            .tab_view()
            .and_then(crate::compare::RangeView::range)
        else {
            return ReviewScope::Off;
        };
        if status.branch.oid.as_deref() != Some(range.tip.as_str()) {
            return ReviewScope::Off;
        }
        let changed: HashSet<&str> = status.entries.iter().map(|e| e.path.as_str()).collect();
        ReviewScope::Files(
            range
                .files
                .iter()
                .filter(|file| !changed.contains(file.path.as_str()))
                .map(|file| file.path.clone())
                .collect(),
        )
    }

    /// Gives the keyboard to the diff shown on the Changes page.
    fn focus_shown_diff(&self, window: &mut Window, cx: &mut Context<Self>) {
        let committed = match self.model.compare.tab {
            crate::compare::ChangesTab::Uncommitted => false,
            crate::compare::ChangesTab::Branch => self.model.compare_stack.is_open(),
            crate::compare::ChangesTab::Compare | crate::compare::ChangesTab::Review => true,
        };
        let pane = if committed {
            &self.compare_diff_pane
        } else {
            &self.diff_pane
        };
        let handle = pane.read(cx).focus_handle();
        window.focus(&handle, cx);
    }

    /// The box, under the diff, when it is open.
    pub(crate) fn review_box_panel(&self, cx: &Context<Self>) -> Option<Div> {
        let open = self.review_box.as_ref()?;
        let sending = open.sending.is_some();
        let quote = match &open.purpose {
            Purpose::Comment { quote, .. } => quote.as_slice(),
            _ => &[],
        };
        let more = quote.len().saturating_sub(QUOTE_LINES);
        let send = crate::components::keys("⌘↵");
        Some(
            div()
                .key_context(KEY_CONTEXT)
                .on_action(cx.listener(|this, _: &SendReviewComment, _, cx| {
                    this.send_review_comment(cx);
                }))
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .py_2()
                .bg(theme::panel())
                .border_t_1()
                .border_color(theme::hairline_strong())
                .text_sm()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(open.purpose.title()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(send)
                                .child("to send · Esc to cancel"),
                        ),
                )
                .children((!quote.is_empty()).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(theme::editor())
                        .font_family(theme::code_font())
                        .text_xs()
                        .text_color(theme::muted())
                        .children(quote.iter().take(QUOTE_LINES).map(|line| {
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(line.clone())
                        }))
                        .children((more > 0).then(|| {
                            div().child(match more {
                                1 => "and 1 more line".to_owned(),
                                more => format!("and {more} more lines"),
                            })
                        }))
                }))
                // The text area draws its own underline, as the commit message does.
                .child(div().min_h(px(64.)).child(open.area.clone()))
                .children(open.error.as_ref().map(|error| {
                    div()
                        .text_color(theme::error())
                        .children(error.lines().map(|line| div().child(line.to_owned())))
                }))
                .child(buttons(open.purpose.button(), sending, cx)),
        )
    }
}

/// Cancel and the send button; the button waits while the write runs.
fn buttons(label: &'static str, sending: bool, cx: &Context<StatusView>) -> Div {
    let send: Stateful<Div> = div()
        .id("review-box-send")
        .px_3()
        .h(px(26.))
        .flex()
        .items_center()
        .rounded_md()
        .bg(theme::accent())
        .text_color(theme::on_accent())
        .font_weight(FontWeight::MEDIUM)
        .when(sending, |this| this.opacity(0.5))
        .when(!sending, gpui::Styled::cursor_pointer)
        .child(if sending { "Sending…" } else { label })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, _, cx| this.send_review_comment(cx)),
        );
    let cancel: Stateful<Div> = div()
        .id("review-box-cancel")
        .px_3()
        .h(px(26.))
        .flex()
        .items_center()
        .rounded_md()
        .border_1()
        .border_color(theme::button_border())
        .cursor_pointer()
        .child("Cancel")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.close_review_composer(window, cx);
            }),
        );
    div()
        .flex()
        .flex_row()
        .justify_end()
        .items_center()
        .gap_2()
        .child(cancel)
        .child(send)
}
