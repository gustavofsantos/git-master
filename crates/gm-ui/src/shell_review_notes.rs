//! The Review tab of the Changes page (docs/guide/review.md): the review comments of the branch
//! checked out, as cards filtered by state, and beside them, in the left column, the branch's
//! Review message and Copy Review. The comments' lines are shown, written and answered in the
//! diffs of the other tabs; this tab gathers them.

use gm_schema::{CommandKind, Event, OperationId, PlacedThread, ReviewStatus};
use gm_view::review_notes::{self, NotesFilter};
use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Stateful, Subscription, Window,
    actions, div, prelude::*, px,
};

use crate::action_registry::{Action, Args};
use crate::compare::ChangesTab;
use crate::diff_pane::{capitalised, state_colour, state_icon, state_label, tag, unix_now};
use crate::icon;
use crate::shell_history::action_button;
use crate::text_area::TextArea;
use crate::theme;
use crate::view::StatusView;

actions!(gitmaster_review_notes, [SaveReviewMessage]);

/// The key context of the Review message box: its save key works only while it has the keyboard.
const KEY_CONTEXT: &str = "ReviewMessage";

/// Registers the save key of the Review message. Call once at startup.
pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([crate::key_binding::bind(
        "secondary-enter",
        SaveReviewMessage,
        Some(KEY_CONTEXT),
    )]);
}

/// The state of the Review tab that lasts while the window is open.
pub(crate) struct ReviewNotes {
    pub(crate) filter: NotesFilter,
    message: Entity<TextArea>,
    /// The branch whose message the box shows, and the text the store held for it when the box
    /// was last filled. A box whose text is still that text follows the store; an edited one
    /// keeps the edit.
    loaded: Option<(String, String)>,
    /// The write of the message in flight.
    saving: Option<OperationId>,
    /// The file Show in Diff opens on the Branch tab once its range is read.
    jump: Option<String>,
    /// The open comment "Next of N open comments" showed last.
    next: Option<usize>,
    /// The person closed the Review panel beside the diff; its link in the header opens it.
    pub(crate) panel_hidden: bool,
    _subscriptions: Vec<Subscription>,
}

impl ReviewNotes {
    pub(crate) fn new(cx: &mut Context<StatusView>) -> Self {
        let message = cx.new(|cx| {
            TextArea::new(
                "Say what the review is about, or where to start (optional)",
                cx,
            )
            .with_lines(4, 14)
        });
        // The Save button follows the text.
        let subscriptions = vec![cx.observe(&message, |_, _, cx| cx.notify())];
        Self {
            filter: NotesFilter::default(),
            message,
            loaded: None,
            saving: None,
            jump: None,
            next: None,
            panel_hidden: false,
            _subscriptions: subscriptions,
        }
    }
}

impl ReviewNotes {
    /// The open comment to show next out of `count`, going round; `None` when there is none.
    pub(crate) fn next_comment(&mut self, count: usize) -> Option<usize> {
        let index = next_index(self.next, count)?;
        self.next = Some(index);
        Some(index)
    }
}

/// The index after `last` among `count`, back to the first after the last.
fn next_index(last: Option<usize>, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(last.map_or(0, |last| (last + 1) % count))
}

impl StatusView {
    /// The comments of the review of the branch checked out.
    pub(crate) fn review_threads(&self) -> Vec<&PlacedThread> {
        match self.model.status().and_then(|s| s.branch.head.as_deref()) {
            Some(branch) => review_notes::of_branch(self.model.review.threads(), branch),
            None => Vec::new(),
        }
    }

    /// How many comments of the branch's review are not resolved, for the sidebar's badge.
    pub(crate) fn review_unresolved(&self) -> usize {
        review_notes::unresolved(&self.review_threads())
    }

    /// The Review message the store holds for the branch checked out.
    fn stored_review_message(&self) -> (Option<String>, String) {
        let branch = self.head_name();
        let text = branch
            .as_deref()
            .map_or_default(|branch| self.model.review.message(branch).to_owned());
        (branch, text)
    }

    /// Fills the Review message box from the store, unless the person edited it since it was
    /// filled for the same branch. Called after every event, so a message an agent's shell or
    /// another window wrote shows here.
    pub(crate) fn fill_review_message(&mut self, cx: &mut Context<Self>) {
        let (Some(branch), stored) = self.stored_review_message() else {
            self.review_notes.loaded = None;
            return;
        };
        let page = &mut self.review_notes;
        if page.loaded.as_ref() == Some(&(branch.clone(), stored.clone())) {
            return;
        }
        let shown = page.message.read(cx).text().to_owned();
        let untouched = match &page.loaded {
            Some((loaded_branch, loaded)) => *loaded_branch != branch || shown == *loaded,
            None => true,
        };
        if untouched {
            page.message
                .update(cx, |area, cx| area.set_text(&stored, cx));
        }
        page.loaded = Some((branch, stored));
    }

    /// Writes the box's text as the branch's Review message; an empty box removes it.
    pub(crate) fn save_review_message(&mut self, cx: &mut Context<Self>) {
        let (Some(branch), stored) = self.stored_review_message() else {
            self.notify_user("Check out a branch to review it.", cx);
            return;
        };
        let text = self.review_notes.message.read(cx).text().trim().to_owned();
        if self.review_notes.saving.is_some() || text == stored {
            return;
        }
        let id = self
            .engine
            .dispatch(CommandKind::SetReviewMessage { branch, text });
        self.model.review.wrote(id);
        self.review_notes.saving = Some(id);
        cx.notify();
    }

    /// Follows the write of the Review message: when it ends, the box takes the stored text as
    /// its own again, so it reads as saved. A failure is the window's error to show.
    pub(crate) fn settle_review_message(&mut self, event: &Event) {
        if let Event::OperationChanged { id, state, .. } = event
            && self.review_notes.saving == Some(*id)
            && state.is_terminal()
        {
            self.review_notes.saving = None;
        }
    }

    /// Copies the review of the branch: the Review message as the box shows it and the comments
    /// that are not resolved.
    pub(crate) fn copy_review(&mut self, cx: &mut Context<Self>) {
        let Some(branch) = self.head_name() else {
            self.notify_user("Check out a branch to review it.", cx);
            return;
        };
        let base = self
            .model
            .compare
            .branch_view
            .range()
            .map(|range| range.from_name.clone());
        let message = self.review_notes.message.read(cx).text().to_owned();
        let text =
            review_notes::copy_text(&branch, base.as_deref(), &message, &self.review_threads());
        match text {
            Some(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                self.notify_user("Copied the review", cx);
            }
            None => self.notify_user(
                "Nothing to copy: write a Review message or a comment first.",
                cx,
            ),
        }
    }

    /// Shows a comment's lines in a diff: the uncommitted file's when the file has changes in the
    /// working tree, where the comment's lines are; else the Branch tab's, once its range is read,
    /// when the branch changed it; else the file in the Code viewer.
    pub(crate) fn show_note_in_diff(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.select_path(path) {
            if !matches!(
                self.model.compare.tab,
                ChangesTab::Uncommitted | ChangesTab::Branch
            ) {
                self.show_changes_tab(ChangesTab::Branch, cx);
            }
            self.model.compare_stack.close();
            self.load_selected(cx);
            return;
        }
        self.review_notes.jump = Some(path.to_owned());
        self.show_changes_tab(ChangesTab::Branch, cx);
        self.follow_review_jump(window, cx);
    }

    /// Opens the file Show in Diff asked for, once the Branch tab shows a range: its diff when the
    /// range lists it, else the file in the Code viewer. Called after every event.
    pub(crate) fn follow_review_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.compare.tab != ChangesTab::Branch {
            self.review_notes.jump = None;
            return;
        }
        let Some(range) = self.model.compare.branch_view.range() else {
            return;
        };
        let Some(path) = self.review_notes.jump.take() else {
            return;
        };
        match range.files.iter().position(|file| file.path == path) {
            Some(index) => {
                // The whole range's diff is not needed: the file's opens instead.
                let _ = self.model.compare.take_stack_request();
                self.open_compare_file(index, window, cx);
            }
            None => self.run_action(Action::ViewFile, &Args::File(path), window, cx),
        }
    }

    /// The main area of the Review tab: the filter, then the comments it keeps, each a card;
    /// the comment box under them when it is open.
    pub(crate) fn review_notes_area(&self, cx: &Context<Self>) -> Div {
        let threads = &self.review_threads();
        let counts = review_notes::filter_counts(threads);
        let filter = self.review_notes.filter;
        let kept: Vec<&PlacedThread> = threads
            .iter()
            .copied()
            .filter(|placed| filter.keeps(placed))
            .collect();
        let files = {
            let mut paths: Vec<&str> = kept.iter().map(|p| p.thread.anchor.path.as_str()).collect();
            paths.dedup();
            paths.len()
        };
        let filters = div()
            .flex_none()
            .px_4()
            .py_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .children(
                NotesFilter::ALL
                    .into_iter()
                    .zip(counts)
                    .map(|(each, count)| {
                        let selected = each == filter;
                        div()
                            .id(each.label())
                            .px_2()
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .rounded_sm()
                            .cursor_pointer()
                            .when(selected, |item| {
                                item.bg(theme::selected_row())
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .when(!selected, |item| item.text_color(theme::muted()))
                            .child(format!("{} ({count})", each.label()))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    this.review_notes.filter = each;
                                    cx.notify();
                                }),
                            )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .text_right()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(match files {
                        0 => String::new(),
                        1 => "1 file".to_owned(),
                        n => format!("{n} files"),
                    }),
            );
        let list = if kept.is_empty() {
            div()
                .px_4()
                .py_2()
                .text_color(theme::muted())
                .child(empty_notes(filter, threads.is_empty()))
        } else {
            div()
                .px_4()
                .pb_4()
                .flex()
                .flex_col()
                .gap_3()
                .children(kept.into_iter().map(|placed| self.note_card(placed, cx)))
        };
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(filters)
            .child(
                div()
                    .id("review-notes")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(list),
            )
            .children(self.review_box_panel(cx))
    }

    /// One comment: where it is and its state, the code it is on, its messages and its actions.
    fn note_card(&self, placed: &PlacedThread, cx: &Context<Self>) -> Stateful<Div> {
        let thread = &placed.thread;
        let colour = state_colour(placed);
        let place = match placed.placement.lines() {
            Some((start, end)) if start == end => format!("{} · Line {start}", thread.anchor.path),
            Some((start, end)) => format!("{} · Lines {start}–{end}", thread.anchor.path),
            None => format!("{} · Outdated", thread.anchor.path),
        };
        let (first, lines) = match placed.placement.lines() {
            Some((start, _)) if !placed.now.is_empty() => (Some(start), &placed.now),
            _ => (None, &thread.anchor.lines),
        };
        let ctx = self.action_context("");
        let target = Args::Thread(thread.id);
        let resolved = thread.status == ReviewStatus::Resolved;
        let path = thread.anchor.path.clone();
        let actions = div()
            .flex_none()
            .flex()
            .flex_row()
            .gap_2()
            .child(
                button("note-show", "Show in Diff".to_owned(), true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        this.show_note_in_diff(&path, window, cx);
                    }),
                ),
            )
            .when(!resolved, |row| {
                row.child(action_button(
                    Action::ReplyToComment,
                    "note-reply",
                    "Reply",
                    &target,
                    &ctx,
                    cx,
                ))
                .child(action_button(
                    Action::ResolveComment,
                    "note-resolve",
                    "Resolve",
                    &target,
                    &ctx,
                    cx,
                ))
            })
            .when(resolved, |row| {
                row.child(action_button(
                    Action::ReopenComment,
                    "note-reopen",
                    "Reopen",
                    &target,
                    &ctx,
                    cx,
                ))
            });
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon::view(state_icon(placed), icon::SMALL, colour))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_weight(FontWeight::MEDIUM)
                    .child(place),
            )
            .child(tag(state_label(placed), colour))
            .child(actions);
        div()
            .id(("review-note", thread.id))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::hairline())
            .border_l_2()
            .border_color(colour)
            .child(header)
            .child(note_code(first, lines))
            .children(note_messages(placed))
    }

    /// The left column of the Review tab: the Review message of the branch, saved with Save or
    /// ⌘↵, and Copy Review.
    pub(crate) fn review_message_column(&self, cx: &Context<Self>) -> Div {
        let threads = &self.review_threads();
        let (branch, stored) = self.stored_review_message();
        let text = self.review_notes.message.read(cx).text().trim().to_owned();
        let saving = self.review_notes.saving.is_some();
        let changed = text != stored;
        let state = if saving {
            "Saving…"
        } else if changed {
            "Not saved"
        } else if stored.is_empty() {
            "No message"
        } else {
            "Saved"
        };
        let unresolved = review_notes::unresolved(threads);
        let save_key = crate::components::keys("⌘↵");
        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Review message"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(match unresolved {
                                0 => "Nothing unresolved".to_owned(),
                                1 => "1 unresolved".to_owned(),
                                n => format!("{n} unresolved"),
                            }),
                    ),
            )
            .child(
                div()
                    .key_context(KEY_CONTEXT)
                    .on_action(cx.listener(|this, _: &SaveReviewMessage, _, cx| {
                        this.save_review_message(cx);
                    }))
                    .child(self.review_notes.message.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(format!("{state} ·"))
                            .child(save_key)
                            .child("to save"),
                    )
                    .child(
                        button(
                            "review-message-save",
                            "Save".to_owned(),
                            branch.is_some() && changed && !saving,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.save_review_message(cx);
                            }),
                        ),
                    ),
            )
            .child(copy_section(unresolved, cx))
    }
}

/// Copy Review, counting the comments it copies, and what it is for.
fn copy_section(unresolved: usize, cx: &Context<StatusView>) -> Div {
    let copy = if unresolved > 0 {
        format!("Copy Review ({unresolved})")
    } else {
        "Copy Review".to_owned()
    };
    div()
        .pt_2()
        .border_t_1()
        .border_color(theme::hairline())
        .flex()
        .flex_col()
        .gap_2()
        .child(button("review-copy", copy, true).on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, _, cx| this.copy_review(cx)),
        ))
        .child(div().text_xs().text_color(theme::muted()).child(
            "Copies the message and the comments that are not resolved, for an agent. They \
             stay on this computer, in the repository's .git folder, where an agent also reads \
             them with gitmaster review.",
        ))
}

/// The code a comment is on, numbered from `first` when it is placed.
fn note_code(first: Option<u32>, lines: &[String]) -> Div {
    div()
        .flex()
        .flex_col()
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(theme::editor())
        .font_family(theme::code_font())
        .text_xs()
        .children(lines.iter().enumerate().map(|(offset, line)| {
            let number = first
                .and_then(|first| u32::try_from(offset).ok().map(|o| first + o))
                .map_or_default(|n| n.to_string());
            div()
                .flex()
                .flex_row()
                .gap_3()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .w(px(32.))
                        .flex_none()
                        .text_right()
                        .text_color(theme::muted())
                        .child(number),
                )
                .child(line.clone())
        }))
}

/// The comment and its replies: who wrote each, when, and the text.
fn note_messages(placed: &PlacedThread) -> Vec<Div> {
    let now = unix_now();
    let mut messages = Vec::new();
    let mut index = 0;
    while let Some((author, at, body)) = gm_view::review::message(placed, index) {
        let agent = gm_view::review::is_agent(author);
        messages.push(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(capitalised(gm_view::review::who(author))),
                        )
                        .children(agent.then(|| tag("Agent", theme::muted())))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(gm_view::time::relative_time(now, at)),
                        ),
                )
                .children(body.lines().map(|line| div().child(line.to_owned()))),
        );
        index += 1;
    }
    messages
}

/// What the notes list says when its filter keeps nothing.
fn empty_notes(filter: NotesFilter, none_at_all: bool) -> &'static str {
    if none_at_all {
        return "No comment on this branch yet. Comment on lines in a diff of Changed Files or of \
                the Changes page.";
    }
    match filter {
        NotesFilter::Unresolved => "Every comment is resolved.",
        NotesFilter::Resolved => "No comment is resolved yet.",
        NotesFilter::All => "No comment on this branch yet.",
    }
}

/// A plain outlined button; a disabled one is muted.
fn button(id: &'static str, label: String, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px_2()
        .h(px(24.))
        .flex()
        .items_center()
        .rounded_sm()
        .border_1()
        .border_color(theme::button_border())
        .text_xs()
        .when(enabled, gpui::Styled::cursor_pointer)
        .when(!enabled, |b| b.text_color(theme::muted()))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::next_index;

    #[test]
    fn the_next_comment_goes_round_the_open_ones() {
        assert_eq!(next_index(None, 0), None);
        assert_eq!(next_index(None, 3), Some(0));
        assert_eq!(next_index(Some(1), 3), Some(2));
        assert_eq!(next_index(Some(2), 3), Some(0));
        // A list that shrank starts again inside it.
        assert_eq!(next_index(Some(5), 2), Some(0));
    }
}
