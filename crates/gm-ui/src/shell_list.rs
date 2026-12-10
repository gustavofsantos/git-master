//! The left column of the Changes page: the tabs at its top, then on Uncommitted the commit
//! box (UI redesign, slice 2), the heading and the change list, its files grouped under their
//! folders with a box each. The Branch and Compare tabs draw their own column (`shell_compare`).

use std::ops::Range;

use gm_schema::{Change, StatusEntry};
use gpui::{
    Context, Div, Hsla, MouseButton, MouseDownEvent, Stateful, Window, div, prelude::*, px,
    uniform_list,
};

use crate::action_registry::{Action, Args};
use crate::change_tree::{self, Check, Row};
use crate::compare::ChangesTab;
use crate::components;
use crate::icon::{self, Icon};
use crate::resize::{self, LEFT};
use crate::resize_handle::{self, Edge};
use crate::submodule::{self, Submodules};
use crate::theme;
use crate::view::{KEY_CONTEXT, StatusView};
use crate::{CloseContextMenu, OpenContextMenu, Refresh, SelectNext, SelectPrev, ToggleStage};

/// A row of the change list: 36 px, as the layout board has it.
const ROW_HEIGHT: f32 = 24.;

impl StatusView {
    /// The left column at `width`, with its commit box `commit_height` tall at
    /// its bottom. Its right edge is the strip that resizes the column.
    pub(crate) fn left_column(
        &self,
        width: f32,
        commit_height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let width_strip = resize_handle::handle(
            "left-column-resize",
            Edge::Right,
            width,
            LEFT,
            |this: &mut StatusView, width, _| this.left_width = width,
            |this: &mut StatusView, _| this.left_width = resize::LEFT_DEFAULT,
            cx,
        );
        let column = div()
            .relative()
            .w(px(width))
            .flex_none()
            .h_full()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(theme::hairline());
        // The uncommitted files, then on the Branch scope what the branch committed, then the
        // composer at the bottom. Compare is read-only and has no composer; Review holds the
        // branch's Review message.
        let column = match self.model.compare.tab {
            ChangesTab::Uncommitted | ChangesTab::Branch => {
                let branch = self.model.compare.tab == ChangesTab::Branch;
                column
                    .child(self.uncommitted_section(cx))
                    .when(branch, |column| column.child(self.committed_section(cx)))
                    .child(self.commit_block(commit_height, cx))
            }
            ChangesTab::Review => column.child(self.review_message_column(cx)),
            ChangesTab::Compare => column.child(self.compare_column(cx)),
        };
        column.child(width_strip)
    }

    /// UNCOMMITTED, how many of its files are selected for the commit, and the list. A clean
    /// tree takes only the room of its notice.
    fn uncommitted_section(&self, cx: &Context<Self>) -> Div {
        let entries = self.model.entries();
        let staged = entries
            .iter()
            .filter(|entry| entry.staged.is_some())
            .count();
        let detail = if entries.is_empty() {
            String::new()
        } else {
            format!("{staged} of {} selected", entries.len())
        };
        div()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .when(entries.is_empty(), gpui::Styled::flex_none)
            .when(!entries.is_empty(), gpui::Styled::flex_1)
            .child(components::section_heading("Uncommitted", detail))
            .child(self.change_list(cx))
    }

    /// The file list. It is always rendered and always holds the list focus,
    /// so the list keys have a place to go even when there is nothing to list.
    fn change_list(&self, cx: &Context<Self>) -> Div {
        let count = change_tree::rows(self.model.entries()).len();
        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.list_focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step_file(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.step_file(false, cx)))
            .on_action(cx.listener(|this, _: &Refresh, window, cx| {
                this.run_action(Action::Refresh, &Args::None, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleStage, window, cx| {
                this.toggle_selected(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenContextMenu, window, cx| {
                this.open_selected_file_menu(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseContextMenu, _, cx| {
                this.close_context_menu(cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window: &mut Window, cx| {
                    this.list_focus.focus(window, cx);
                }),
            )
            .child(match self.placeholder() {
                Some(text) => div()
                    .px_3()
                    .py_2()
                    .text_color(theme::muted())
                    .child(text)
                    .into_any_element(),
                None => uniform_list(
                    "change-rows",
                    count,
                    cx.processor(
                        |this: &mut StatusView,
                         range: Range<usize>,
                         _window: &mut Window,
                         cx: &mut Context<StatusView>| {
                            let selected = this.model.selected_row();
                            let entries = this.model.entries();
                            let submodules = &this.model.submodules;
                            let stats = &this.model.change_stats;
                            let rows = change_tree::rows(entries);
                            rows.get(range.clone())
                                .unwrap_or_default()
                                .iter()
                                .zip(range)
                                .map(|(row, position)| match row {
                                    Row::Folder { path, check } => {
                                        folder_row(path, *check, position, cx).into_any_element()
                                    }
                                    Row::File {
                                        index,
                                        name,
                                        check,
                                        indented,
                                    } => {
                                        let Some(entry) = entries.get(*index) else {
                                            return div().into_any_element();
                                        };
                                        let shown = Shown {
                                            name,
                                            check: *check,
                                            indented: *indented,
                                            selected: selected == Some(*index),
                                            counts: line_counts(stats, &entry.path),
                                        };
                                        file_row(entry, &shown, *index, submodules, cx)
                                            .into_any_element()
                                    }
                                })
                                .collect()
                        },
                    ),
                )
                .track_scroll(&self.scroll)
                .flex_1()
                .min_h(px(0.))
                .into_any_element(),
            })
    }

    fn placeholder(&self) -> Option<&'static str> {
        match self.model.status() {
            None if self.model.loading => Some("Loading…"),
            None => Some("No repository is open."),
            Some(_) if self.model.entry_count() == 0 => Some("Working tree clean."),
            Some(_) => None,
        }
    }
}

/// One file: its status letter and its full path. A discreet dot after the
/// letter marks a file that has something staged. A submodule has the folder
/// icon instead of the letter, and its branch and marks after its path.
fn file_row(
    entry: &StatusEntry,
    shown: &Shown<'_>,
    index: usize,
    submodules: &Submodules,
    cx: &Context<StatusView>,
) -> Stateful<Div> {
    let selected = shown.selected;
    let (letter, colour) = status_letter(entry);
    let label = match entry.orig_path.as_deref() {
        Some(orig) => format!("{}  ← {orig}", shown.name),
        None => shown.name.to_owned(),
    };
    let marks = entry
        .submodule
        .map(|change| submodule::marks(change, submodules.detail(&entry.path)).join(" · "));
    let is_submodule = entry.submodule.is_some();
    let path = entry.path.clone();
    let check = shown.check.map(|check| {
        let action = check.file_action();
        let target = entry.path.clone();
        let view = cx.entity().downgrade();
        components::selection_mark(("file-check", index), mark(check), move |window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.run_action(action, &Args::File(target.clone()), window, cx);
            });
        })
    });
    div()
        .id(("file-row", index))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(ROW_HEIGHT))
        .px_3()
        .when(shown.indented, |row| row.pl(px(INDENT)))
        .when(index % 2 == 1, |row| row.bg(theme::zebra()))
        .when(selected, |row| row.bg(theme::selected_row()))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.select_row(index, cx);
                // A double-click on a submodule opens it in its own window.
                if event.click_count == 2 && is_submodule {
                    this.run_action(Action::OpenSubmodule, &Args::File(path.clone()), window, cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_file_menu(index, event.position, window, cx);
            }),
        )
        .child(div().w(px(14.)).flex_none().children(check))
        .child(match entry.submodule {
            Some(_) => div()
                .w(px(14.))
                .flex_none()
                .flex()
                .items_center()
                .child(icon::view(Icon::Folder, icon::SMALL, theme::muted()))
                .into_any_element(),
            None => div()
                .w(px(14.))
                .flex_none()
                .font_family(theme::code_font())
                .text_color(colour)
                .child(letter.to_string())
                .into_any_element(),
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
        .children(marks.map(|text| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_xs()
                .text_color(theme::muted())
                .child(text)
        }))
        .children(shown.counts.clone().map(|text| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_xs()
                .text_color(theme::muted())
                .child(text)
        }))
}

/// How a file row is drawn: its name in its folder, its box, its indent and its selection.
struct Shown<'a> {
    name: &'a str,
    check: Option<Check>,
    indented: bool,
    selected: bool,
    /// The lines the file adds and removes, `+42 −8`; none for an untracked or binary file.
    counts: Option<String>,
}

/// The lines `path` adds and removes on both sides of the working tree, as `+42 −8`. `None`
/// when neither side counts it: an untracked or a binary file.
#[must_use]
pub fn line_counts(stats: &gm_schema::ChangeStats, path: &str) -> Option<String> {
    let mut found = false;
    let (mut added, mut deleted) = (0, 0);
    for counts in stats.staged.iter().chain(&stats.unstaged) {
        if counts.path == path {
            found = true;
            added += counts.added;
            deleted += counts.deleted;
        }
    }
    found.then(|| {
        let mut parts = Vec::new();
        if added > 0 {
            parts.push(format!("+{added}"));
        }
        if deleted > 0 {
            parts.push(format!("\u{2212}{deleted}"));
        }
        if parts.is_empty() {
            "\u{b1}0".to_owned()
        } else {
            parts.join(" ")
        }
    })
}

/// The left padding of a file drawn under its folder's row.
const INDENT: f32 = 28.;

/// A folder of the list: its tri-state box, which stages or unstages the files in it, and
/// its path, muted.
fn folder_row(
    path: &str,
    check: Option<Check>,
    position: usize,
    cx: &Context<StatusView>,
) -> Stateful<Div> {
    let check = check.map(|check| {
        let action = check.folder_action();
        let target = path.to_owned();
        let view = cx.entity().downgrade();
        components::selection_mark(
            ("folder-check", position),
            mark(check),
            move |window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.run_action(action, &Args::File(target.clone()), window, cx);
                });
            },
        )
    });
    div()
        .id(("folder-row", position))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(div().w(px(14.)).flex_none().children(check))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(theme::code_font())
                .text_color(theme::muted())
                .child(path.to_owned()),
        )
}

fn mark(check: Check) -> components::Mark {
    match check {
        Check::Checked => components::Mark::All,
        Check::Mixed => components::Mark::Part,
        Check::Unchecked => components::Mark::None,
    }
}

/// The letter that stands for the file: `?` untracked, `U` conflicted, else the
/// unstaged change, else the staged one. Its colour is that side's.
fn status_letter(entry: &StatusEntry) -> (char, Hsla) {
    if entry.untracked {
        return ('?', theme::untracked());
    }
    if entry.conflicted {
        return ('U', theme::error());
    }
    match (entry.unstaged, entry.staged) {
        (Some(change), _) => (change_letter(change), theme::unstaged()),
        (None, Some(change)) => (change_letter(change), theme::staged()),
        (None, None) => (' ', theme::muted()),
    }
}

pub(crate) fn change_letter(change: Change) -> char {
    match change {
        Change::Added => 'A',
        Change::Modified => 'M',
        Change::Deleted => 'D',
        Change::Renamed => 'R',
        Change::Copied => 'C',
        Change::TypeChanged => 'T',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(staged: Option<Change>, unstaged: Option<Change>) -> StatusEntry {
        StatusEntry {
            path: "a.txt".into(),
            orig_path: None,
            staged,
            unstaged,
            untracked: false,
            conflicted: false,
            submodule: None,
        }
    }

    #[test]
    fn the_letter_is_the_unstaged_change_first() {
        assert_eq!(
            status_letter(&entry(Some(Change::Added), Some(Change::Modified))).0,
            'M'
        );
        assert_eq!(status_letter(&entry(Some(Change::Added), None)).0, 'A');
        assert_eq!(status_letter(&entry(None, Some(Change::Deleted))).0, 'D');
    }

    #[test]
    fn every_change_kind_has_its_letter() {
        let letters: Vec<char> = [
            Change::Added,
            Change::Modified,
            Change::Deleted,
            Change::Renamed,
            Change::Copied,
            Change::TypeChanged,
        ]
        .into_iter()
        .map(change_letter)
        .collect();
        assert_eq!(letters, ['A', 'M', 'D', 'R', 'C', 'T']);
    }

    #[test]
    fn untracked_and_conflicted_have_their_own_letters() {
        let untracked = StatusEntry {
            untracked: true,
            ..entry(None, None)
        };
        let conflicted = StatusEntry {
            conflicted: true,
            ..entry(None, None)
        };
        assert_eq!(status_letter(&untracked).0, '?');
        assert_eq!(status_letter(&conflicted).0, 'U');
    }
}

#[cfg(test)]
mod line_count_tests {
    use gm_schema::{ChangeStats, LineCounts};

    use super::line_counts;

    fn counts(path: &str, added: u32, deleted: u32) -> LineCounts {
        LineCounts {
            path: path.to_owned(),
            added,
            deleted,
        }
    }

    #[test]
    fn a_file_counts_the_lines_of_both_sides_together() {
        let stats = ChangeStats {
            unstaged: vec![counts("a.rs", 2, 1), counts("b.rs", 0, 3)],
            staged: vec![counts("a.rs", 40, 7)],
        };
        assert_eq!(
            line_counts(&stats, "a.rs").as_deref(),
            Some("+42 \u{2212}8")
        );
        assert_eq!(line_counts(&stats, "b.rs").as_deref(), Some("\u{2212}3"));
        assert_eq!(line_counts(&stats, "new.txt"), None);
    }
}
