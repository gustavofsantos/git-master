//! The Review page (docs/guide/review.md): the review of the branch checked out. Its header names
//! the branch and its base and copies the review; **Changed Files** is the Branch tab's range with
//! its diff, where the comments show under their lines; **Review Notes** lists the branch's
//! comments, with the Review message beside them.
//!
//! The page reads the same range as the Changes page's Branch tab (`CompareState::reviewing`), so
//! the base picked on one is the base of the other.

use gm_schema::{CommandKind, Event, OperationId, PlacedThread, ReviewStatus};
use gm_view::review_page::{self, NotesFilter};
use gpui::{
    Context, Div, Entity, FontWeight, KeyBinding, MouseButton, MouseDownEvent, Stateful,
    Subscription, Window, actions, div, prelude::*, px,
};

use crate::action_registry::{Action, Args, shortcut_text};
use crate::compare::RangeView;
use crate::diff_pane::{capitalised, state_colour, state_icon, state_label, tag, unix_now};
use crate::icon;
use crate::shell_history::action_button;
use crate::text_area::TextArea;
use crate::theme;
use crate::view::{Screen, StatusView};

actions!(gitmaster_review_page, [SaveReviewMessage]);

/// The key context of the Review message box: its save key works only while it has the keyboard.
const KEY_CONTEXT: &str = "ReviewMessage";

/// The height of the page's tab bar, as the Changes page has it.
const TAB_HEIGHT: f32 = 32.;

/// The width of the Review message panel beside the notes.
const SUMMARY_WIDTH: f32 = 340.;

/// Registers the save key of the Review message. Call once at startup.
pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([KeyBinding::new(
        "secondary-enter",
        SaveReviewMessage,
        Some(KEY_CONTEXT),
    )]);
}

/// The tab of the Review page on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReviewTab {
    #[default]
    Files,
    Notes,
}

/// The state of the Review page that lasts while the window is open.
pub(crate) struct ReviewPage {
    pub(crate) tab: ReviewTab,
    pub(crate) filter: NotesFilter,
    message: Entity<TextArea>,
    /// The branch whose message the box shows, and the text the store held for it when the box
    /// was last filled. A box whose text is still that text follows the store; an edited one
    /// keeps the edit.
    loaded: Option<(String, String)>,
    /// The write of the message in flight.
    saving: Option<OperationId>,
    _subscriptions: Vec<Subscription>,
}

impl ReviewPage {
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
            tab: ReviewTab::default(),
            filter: NotesFilter::default(),
            message,
            loaded: None,
            saving: None,
            _subscriptions: subscriptions,
        }
    }
}

impl StatusView {
    /// Opens the Review page and reads the branch's range, as the Branch tab does.
    pub(crate) fn show_review(&mut self, cx: &mut Context<Self>) {
        self.set_screen(Screen::Review, cx);
        self.fill_review_message(cx);
        cx.notify();
    }

    /// The comments of the review of the branch checked out.
    pub(crate) fn review_threads(&self) -> Vec<&PlacedThread> {
        match self.model.status().and_then(|s| s.branch.head.as_deref()) {
            Some(branch) => review_page::of_branch(self.model.review.threads(), branch),
            None => Vec::new(),
        }
    }

    /// How many comments of the branch's review are not resolved, for the sidebar's badge.
    pub(crate) fn review_unresolved(&self) -> usize {
        review_page::unresolved(&self.review_threads())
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
            self.review_page.loaded = None;
            return;
        };
        let page = &mut self.review_page;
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
        let text = self.review_page.message.read(cx).text().trim().to_owned();
        if self.review_page.saving.is_some() || text == stored {
            return;
        }
        let id = self
            .engine
            .dispatch(CommandKind::SetReviewMessage { branch, text });
        self.model.review.wrote(id);
        self.review_page.saving = Some(id);
        cx.notify();
    }

    /// Follows the write of the Review message: when it ends, the box takes the stored text as
    /// its own again, so it reads as saved. A failure is the window's error to show.
    pub(crate) fn settle_review_message(&mut self, event: &Event) {
        if let Event::OperationChanged { id, state, .. } = event
            && self.review_page.saving == Some(*id)
            && state.is_terminal()
        {
            self.review_page.saving = None;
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
        let message = self.review_page.message.read(cx).text().to_owned();
        let text =
            review_page::copy_text(&branch, base.as_deref(), &message, &self.review_threads());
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

    fn show_review_tab(&mut self, tab: ReviewTab, cx: &mut Context<Self>) {
        self.review_page.tab = tab;
        cx.notify();
    }

    /// Shows a comment's file: its diff on Changed Files when the branch changed it, else the
    /// file in the Code viewer.
    fn show_note_in_diff(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let index = self
            .model
            .compare
            .branch_view
            .range()
            .and_then(|range| range.files.iter().position(|file| file.path == path));
        match index {
            Some(index) => {
                self.review_page.tab = ReviewTab::Files;
                self.open_compare_file(index, window, cx);
            }
            None => self.run_action(Action::ViewFile, &Args::File(path.to_owned()), window, cx),
        }
    }

    /// The page: its header, its tabs and the tab shown.
    pub(crate) fn review_page(&self, left_width: f32, cx: &mut Context<Self>) -> Div {
        let threads = self.review_threads();
        let body = match self.review_page.tab {
            ReviewTab::Files => div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(px(left_width))
                        .flex_none()
                        .h_full()
                        .flex()
                        .flex_col()
                        .border_r_1()
                        .border_color(theme::hairline())
                        .child(self.base_picker(cx))
                        .child(self.compare_list(cx)),
                )
                .child(self.compare_diff_area(cx)),
            ReviewTab::Notes => div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_row()
                .child(self.notes_column(&threads, cx))
                .child(self.summary_panel(&threads, cx)),
        };
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .child(self.review_header(&threads, cx))
            .child(self.review_tab_bar(&threads, cx))
            .child(body)
    }

    /// `Review · topic → main`, the range's totals, and Copy Review.
    fn review_header(&self, threads: &[&PlacedThread], cx: &Context<Self>) -> Div {
        let range = self.model.compare.branch_view.range();
        let title = match (self.head_name(), range) {
            (Some(branch), Some(range)) => format!("Review · {branch} → {}", range.from_name),
            (Some(branch), None) => format!("Review · {branch}"),
            (None, _) => "Review".to_owned(),
        };
        let totals = match &self.model.compare.branch_view {
            RangeView::Failed(message) => message.clone(),
            view => view.range().map_or_default(crate::compare::totals),
        };
        let unresolved = review_page::unresolved(threads);
        let copy = if unresolved > 0 {
            format!("Copy Review ({unresolved})")
        } else {
            "Copy Review".to_owned()
        };
        div()
            .h(px(44.))
            .flex_none()
            .px_4()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(totals),
            )
            .child(button("review-copy", copy, true).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.copy_review(cx)),
            ))
    }

    /// **Changed Files (n)** and **Review Notes (n)**; the one shown is underlined.
    fn review_tab_bar(&self, threads: &[&PlacedThread], cx: &Context<Self>) -> Div {
        let files = self
            .model
            .compare
            .branch_view
            .range()
            .map(|range| range.files.len() + range.more_files);
        let tabs = [
            (
                ReviewTab::Files,
                match files {
                    Some(count) => format!("Changed Files ({count})"),
                    None => "Changed Files".to_owned(),
                },
            ),
            (
                ReviewTab::Notes,
                format!("Review Notes ({})", threads.len()),
            ),
        ];
        let current = self.review_page.tab;
        div()
            .px_3()
            .h(px(TAB_HEIGHT))
            .flex_none()
            .flex()
            .flex_row()
            .items_end()
            .gap_1()
            .border_b_1()
            .border_color(theme::hairline())
            .children(tabs.into_iter().map(|(tab, label)| {
                let selected = tab == current;
                div()
                    .id(match tab {
                        ReviewTab::Files => "review-tab-files",
                        ReviewTab::Notes => "review-tab-notes",
                    })
                    .px_2()
                    .h(px(TAB_HEIGHT - 4.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .border_b_2()
                    .border_color(if selected {
                        theme::accent()
                    } else {
                        theme::hairline()
                    })
                    .when(selected, |item| item.font_weight(FontWeight::MEDIUM))
                    .when(!selected, |item| item.text_color(theme::muted()))
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.show_review_tab(tab, cx);
                        }),
                    )
            }))
    }

    /// The filter, then the comments it keeps, each a card; the comment box under them when it
    /// is open.
    fn notes_column(&self, threads: &[&PlacedThread], cx: &Context<Self>) -> Div {
        let counts = review_page::filter_counts(threads);
        let filter = self.review_page.filter;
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
                                    this.review_page.filter = each;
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

    /// The Review message of the branch, saved with Save or ⌘↵, and Copy Review.
    fn summary_panel(&self, threads: &[&PlacedThread], cx: &Context<Self>) -> Div {
        let (branch, stored) = self.stored_review_message();
        let text = self.review_page.message.read(cx).text().trim().to_owned();
        let saving = self.review_page.saving.is_some();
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
        let unresolved = review_page::unresolved(threads);
        let save_key = shortcut_text("⌘↵");
        div()
            .w(px(SUMMARY_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .border_l_1()
            .border_color(theme::hairline())
            .bg(theme::panel())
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
                    .child(self.review_page.message.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::muted())
                            .child(format!("{state} · {save_key} to save")),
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
            .child(div().text_xs().text_color(theme::muted()).child(
                "The message and the comments stay on this computer, in the repository's .git \
                 folder, where an agent reads them with gitmaster review.",
            ))
    }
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
