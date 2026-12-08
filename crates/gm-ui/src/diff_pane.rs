//! The diff of the selected file, one side at a time (Staged or Unstaged), with
//! chunk actions in each hunk header and stage and unstage by line. The
//! read-only pane (H4c) shows every file of a commit in one list instead. The
//! rows and the selection rules live in `diff_rows`; this file draws them and
//! maps keys and clicks onto them.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gm_schema::{
    Change, CommitFile, FileDiff, HighlightSpan, LineKind, PlacedThread, ReviewStatus, StageTarget,
};
use gm_view::diff_marks;
use gm_view::review::{ThreadPart, Turn};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, EventEmitter, FocusHandle, FontWeight,
    HighlightStyle, Hsla, IntoElement, KeyBinding, Pixels, Render, ScrollEvent, ScrollStrategy,
    StyledText, UnderlineStyle, UniformListScrollHandle, Window, actions, div, font, prelude::*,
    px, uniform_list,
};

use crate::action_registry::{Action, Args};
use crate::diff_rows::{
    Apply, Cell, Diffs, Layout, LineKey, Mode, Press, Row, Selection, Side, SplitRow, SplitRows,
    StackFile, build_rows, build_stack, change_counts, changed_keys_between, complete_pairs,
    concat_hunks, controls, default_side, file_at_row, file_notice, file_open_line,
    hunk_header_text, hunk_selection_count, hunks_of, max_scroll_columns, next_changed_line,
    next_hunk_header, no_newline_mark, notice_text, open_file_refusal, open_target, press,
    prev_changed_line, prev_hunk_header, scroll_padding, split_cell_on_cursor, split_new_lines,
    split_pairs, split_rows, step_from_top, unified_new_lines,
};
use crate::icon::{self, Icon};
use crate::shell_history::{change_color, file_counts, path_label};
use crate::shell_list::change_letter;
use crate::theme;

/// The key context the pane's bindings are scoped to.
const CONTEXT: &str = "DiffPane";
/// The key context of the read-only pane of a commit (H4, H4c). Its keys are
/// listed in `COMMIT_KEYS`: no vim-style letters, and Up and Down scroll.
const CONTEXT_READ_ONLY: &str = "DiffPaneReadOnly";

/// One key of a diff pane: its keystroke, the action it runs (by name, see
/// `binding`) and what it does. `secondary` is what gpui reads as Cmd on macOS
/// and Ctrl elsewhere (`resolve_secondary`), so one table serves both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyRow {
    keys: &'static str,
    action: &'static str,
    /// Read by the tests; the bindings only need `keys` and `action`.
    #[cfg_attr(not(test), allow(dead_code))]
    what: &'static str,
}

/// The keys of the Working Copy diff (`CONTEXT`). No letter is bound on its
/// own: a letter key is Shift with the secondary modifier. Up and Down move the
/// cursor by changed line; Ctrl+Shift+N and B go to the next and the previous
/// hunk. The letters avoid the registry's shortcuts (⇧⌘R restack, ⇧⌘P push), the
/// text area's redo (⇧⌘Z), the palette and quit (⌘K, ⌘Q), and Ctrl+Shift+U, which
/// is the Unicode entry of `IBus` on GNOME: that key never reaches the app there.
const WORKING_KEYS: [KeyRow; 12] = [
    KeyRow {
        keys: "up",
        action: "PrevChangedLine",
        what: "Previous changed line",
    },
    KeyRow {
        keys: "down",
        action: "NextChangedLine",
        what: "Next changed line",
    },
    KeyRow {
        keys: "secondary-shift-n",
        action: "NextHunk",
        what: "Next hunk",
    },
    KeyRow {
        keys: "secondary-shift-b",
        action: "PrevHunk",
        what: "Previous hunk",
    },
    KeyRow {
        keys: "space",
        action: "ToggleLine",
        what: "Select or clear the line",
    },
    KeyRow {
        keys: "secondary-shift-v",
        action: "ToggleVisual",
        what: "Visual selection",
    },
    KeyRow {
        keys: "secondary-shift-a",
        action: "StageHunkUnderCursor",
        what: "Stage or unstage the chunk under the cursor",
    },
    KeyRow {
        keys: "secondary-shift-s",
        action: "StageSelectedLines",
        what: "Stage the selected lines",
    },
    KeyRow {
        keys: "secondary-shift-i",
        action: "UnstageSelectedLines",
        what: "Unstage the selected lines",
    },
    KeyRow {
        keys: "escape",
        action: "ClearSelection",
        what: "Clear the selection",
    },
    KeyRow {
        keys: "secondary-shift-o",
        action: "OpenFileAtTop",
        what: "Open the file at the first line in view",
    },
    KeyRow {
        keys: "secondary-shift-c",
        action: "CommentOnLines",
        what: "Comment on the selected lines, or the line under the cursor",
    },
];

/// The keys of the commit's stacked diff (H4c, H4c-keys), bound in the read-only
/// context only. Up and Down scroll a row; the file keys wrap around.
const COMMIT_KEYS: [KeyRow; 8] = [
    KeyRow {
        keys: "secondary-shift-n",
        action: "NextFile",
        what: "Next file",
    },
    KeyRow {
        keys: "secondary-shift-p",
        action: "PrevFile",
        what: "Previous file",
    },
    KeyRow {
        keys: "secondary-shift-o",
        action: "OpenFileAtTop",
        what: "Open the file at the first line in view",
    },
    KeyRow {
        keys: "up",
        action: "ScrollLineUp",
        what: "Scroll up one row",
    },
    KeyRow {
        keys: "down",
        action: "ScrollLineDown",
        what: "Scroll down one row",
    },
    KeyRow {
        keys: "pageup",
        action: "ScrollPageUp",
        what: "Scroll up one page",
    },
    KeyRow {
        keys: "pagedown",
        action: "ScrollPageDown",
        what: "Scroll down one page",
    },
    KeyRow {
        keys: "escape",
        action: "LeaveCommit",
        what: "Back to the commit",
    },
];

/// The keystroke as gpui reads it on the given platform: `secondary` is Cmd on
/// macOS and Ctrl elsewhere (gpui 0.2.2, `Keystroke::parse`).
#[cfg(test)]
fn resolve_secondary(keys: &str, mac: bool) -> String {
    keys.replacen("secondary", if mac { "cmd" } else { "ctrl" }, 1)
}

/// The keystroke as the registry writes shortcuts on macOS: ⌥, ⇧ and ⌘ in that
/// order, then the key in capitals (⇧⌘R, ⌥⌘C).
#[cfg(test)]
fn mac_glyph(keys: &str) -> String {
    let (mut alt, mut shift, mut cmd) = ("", "", "");
    let mut key = String::new();
    for part in keys.split('-') {
        match part {
            "secondary" | "cmd" => cmd = "⌘",
            "shift" => shift = "⇧",
            "alt" => alt = "⌥",
            other => key = other.to_uppercase(),
        }
    }
    format!("{alt}{shift}{cmd}{key}")
}

/// Height of every list row; `uniform_list` needs equal heights.
const ROW_HEIGHT: f32 = 22.;

/// Columns the split view moves per wheel step, sideways.
const SCROLL_STEP: usize = 4;

const PAIR_WARNING: &str = "Half-staged −/+ pair: the index would lose both the old and the new line, and may not compile.";

actions!(
    diff_pane,
    [
        NextChangedLine,
        PrevChangedLine,
        NextHunk,
        PrevHunk,
        ToggleLine,
        StageHunkUnderCursor,
        StageSelectedLines,
        UnstageSelectedLines,
        ClearSelection,
        ToggleVisual,
        PrevFile,
        NextFile,
        OpenFileAtTop,
        LeaveCommit,
        ScrollLineUp,
        ScrollLineDown,
        ScrollPageUp,
        ScrollPageDown,
        CommentOnLines,
    ]
);

/// What the pane asks the shell to do; the shell turns it into a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffPaneEvent {
    /// A chunk action from a hunk header, run through the action registry.
    Chunk {
        action: Action,
        args: Args,
    },
    /// Stage or unstage of selected lines, sent to the engine as is.
    Stage(StageTarget),
    Unstage(StageTarget),
    /// Escape in a read-only pane: back to the commit view.
    LeaveCommit,
    /// Open File: the shell opens `path` in the Code viewer at `line`, on
    /// the new side of the diff.
    OpenFile {
        path: String,
        line: Option<u32>,
    },
    /// The user chose a layout in the header; the shell saves it.
    LayoutChosen(Layout),
    /// A review action on lines or on a comment, run through the action registry.
    Run {
        action: Action,
        args: Args,
    },
}

/// Which lines of a pane are lines of the working tree as it is, so review comments show under
/// them and are written on them. Other lines are not, or not yet, in the working tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ReviewScope {
    #[default]
    Off,
    /// The Working Copy: the unstaged side, and the staged side of a file with nothing unstaged.
    Working,
    /// A stack whose new side is `HEAD`: these files have no change in the working tree.
    Files(HashSet<String>),
}

/// One row of the list as drawn: a row of the diff (an index into the rows of the layout), or a
/// row of the review thread `thread` (an index into `review`) under the line it ends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Base(usize),
    Thread { thread: usize, part: ThreadPart },
}

/// How far a thread is set in from the left of the list, and the padding inside it.
const THREAD_INSET: f32 = 28.;
const THREAD_PADDING: f32 = 10.;
/// The width the text of a thread is cut to before the list was ever measured.
const FALLBACK_WRAP: f32 = 640.;

/// What a hunk's lines are drawn with beyond their text.
struct HunkMarks {
    /// The changed part of each line, against the line it replaces.
    words: Vec<Option<Range<usize>>>,
    /// The syntax spans of each line; all empty when the hunk is not colored.
    spans: Vec<Vec<HighlightSpan>>,
    /// Whether the hunk has syntax colors. Its plain text is then the code's text color, not
    /// the added or removed color.
    colored: bool,
}

/// The most diff lines a pane colors by syntax. Past it the lines are drawn plain, so a large
/// diff opens as fast as before.
const SYNTAX_LINE_LIMIT: usize = 4_000;

/// Visual mode: where it started, and the selection made before it.
struct Visual {
    anchor: usize,
    base: Selection,
}

pub struct DiffPane {
    focus: FocusHandle,
    /// What the pane is for; decides which controls it draws and accepts.
    mode: Mode,
    scroll: UniformListScrollHandle,
    unstaged: Option<FileDiff>,
    staged: Option<FileDiff>,
    /// The side shown: its hunks are the only ones in `rows`.
    side: Side,
    rows: Vec<Row>,
    /// How the rows are drawn. The cursor and the selection always follow
    /// `rows`; `split` is the same hunks paired for the split view.
    layout: Layout,
    /// Whether the file header carries the Unified/Split switch. The Changes page has it in
    /// its own header instead.
    layout_switch: bool,
    split: SplitRows,
    /// Columns the split cells are scrolled sideways by. Shared by both sides.
    scroll_columns: usize,
    selection: Selection,
    /// Index into `rows`.
    cursor: usize,
    visual: Option<Visual>,
    /// The apply key pressed once while its selection splits a pair.
    pending: Option<Apply>,
    /// The hunk whose discard waits for its confirmation.
    discard_armed: Option<usize>,
    /// A read-only pane's stack (H4c): the files in order, how many more the
    /// detail did not list, and the row each file starts at in each layout.
    stack_files: Vec<CommitFile>,
    stack_more: usize,
    unified_starts: Vec<usize>,
    split_starts: Vec<usize>,
    /// The working copy's file is not on disk (its diff deletes it), so Open File
    /// is refused. Set with the diffs.
    deleted: bool,
    /// The review threads of the repository, and which lines here are the working tree's.
    review: Vec<PlacedThread>,
    review_scope: ReviewScope,
    /// The threads folded or unfolded by hand, against `starts_folded`.
    toggled: HashSet<u64>,
    /// The rows as drawn when a thread shows; empty when none does, and the rows of the layout
    /// are drawn as they are. `slot_of_base` and `base_of_slot` map one onto the other.
    slots: Vec<Slot>,
    slot_of_base: Vec<usize>,
    base_of_slot: Vec<usize>,
    /// The file of each hunk of a stack, by hunk index.
    hunk_file: Vec<usize>,
    /// The word marks and syntax colors of each hunk, by side and hunk index.
    marks: HashMap<(Side, usize), HunkMarks>,
    /// The width the threads' text was cut to: the list's, when it was last drawn.
    wrap_width: Pixels,
}

impl EventEmitter<DiffPaneEvent> for DiffPane {}

/// Both sides' hunks, borrowed from two optional diffs.
fn sides<'a>(unstaged: Option<&'a FileDiff>, staged: Option<&'a FileDiff>) -> Diffs<'a> {
    Diffs {
        unstaged: hunks_of(unstaged),
        staged: hunks_of(staged),
    }
}

impl DiffPane {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::with_mode(Mode::Working, cx)
    }

    /// A pane that only shows one file of a commit (H4).
    /// Leaves the Unified/Split switch to the page around the pane.
    pub fn hide_layout_switch(&mut self) {
        self.layout_switch = false;
    }

    pub fn read_only(cx: &mut Context<Self>) -> Self {
        Self::with_mode(Mode::ReadOnly, cx)
    }

    fn with_mode(mode: Mode, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            mode,
            scroll: UniformListScrollHandle::new(),
            unstaged: None,
            staged: None,
            side: Side::Unstaged,
            rows: Vec::new(),
            layout: Layout::Unified,
            layout_switch: true,
            split: SplitRows::default(),
            scroll_columns: 0,
            selection: Selection::default(),
            cursor: 0,
            visual: None,
            pending: None,
            discard_armed: None,
            stack_files: Vec::new(),
            stack_more: 0,
            unified_starts: Vec::new(),
            split_starts: Vec::new(),
            deleted: false,
            review: Vec::new(),
            review_scope: ReviewScope::Off,
            toggled: HashSet::new(),
            slots: Vec::new(),
            slot_of_base: Vec::new(),
            base_of_slot: Vec::new(),
            hunk_file: Vec::new(),
            marks: HashMap::new(),
            wrap_width: px(0.),
        }
    }

    /// Replaces what is shown. `None` for a side means it has no diff (or is
    /// still loading). Selection state resets when the path changes and is kept
    /// when the same path is reloaded and a hunk id is still present. A new
    /// path opens on the side it has changes on; so does a reload whose
    /// current side has emptied.
    pub fn set_diffs(
        &mut self,
        unstaged: Option<FileDiff>,
        staged: Option<FileDiff>,
        deleted: bool,
        cx: &mut Context<Self>,
    ) {
        let new_path = unstaged
            .as_ref()
            .or(staged.as_ref())
            .map(|d| d.path.clone());
        let same_file = self.path() == new_path;
        let kept = if same_file {
            let old = sides(self.unstaged.as_ref(), self.staged.as_ref());
            let new = sides(unstaged.as_ref(), staged.as_ref());
            self.selection.retain_present(old, new)
        } else {
            Selection::default()
        };
        self.unstaged = unstaged;
        self.staged = staged;
        self.deleted = deleted;
        let current_empty = hunks_of(match self.side {
            Side::Unstaged => self.unstaged.as_ref(),
            Side::Staged => self.staged.as_ref(),
        })
        .is_empty();
        if !same_file || current_empty {
            self.side = default_side(
                hunks_of(self.unstaged.as_ref()),
                hunks_of(self.staged.as_ref()),
            );
        }
        self.rebuild_rows(cx);
        self.selection = kept;
        self.visual = None;
        self.pending = None;
        self.discard_armed = None;
        if !same_file {
            self.scroll_columns = 0;
        }
        if same_file {
            self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        } else {
            self.cursor = next_changed_line(&self.rows, self.diffs(), 0).unwrap_or(0);
        }
        cx.notify();
    }

    /// Shows every file of a commit (H4c) in one list, the first `files.len()`
    /// of them, and scrolls it so that file `focus` is at the top. `diffs` has
    /// one diff per file, in order. Nothing is selected and there is no cursor.
    pub fn show_stack(
        &mut self,
        files: Vec<CommitFile>,
        more: usize,
        diffs: Vec<FileDiff>,
        focus: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (hunks, ranges) = concat_hunks(diffs);
        self.hunk_file = ranges
            .iter()
            .enumerate()
            .flat_map(|(file, range)| range.clone().map(move |_| file))
            .collect();
        let spec: Vec<StackFile> = files
            .iter()
            .zip(ranges)
            .map(|(file, hunks)| {
                let renamed = file.old_path.is_some();
                let notice = file_notice(file.change, renamed, file.binary, !hunks.is_empty());
                StackFile { hunks, notice }
            })
            .collect();
        let stacked = build_stack(&hunks, &spec, more);
        self.stack_files = files;
        self.stack_more = more;
        self.unified_starts = stacked.unified_starts;
        self.split_starts = stacked.split_starts;
        self.unstaged = Some(FileDiff {
            path: String::new(),
            old_path: None,
            binary: false,
            hunks,
        });
        self.staged = None;
        self.side = Side::Unstaged;
        self.rows = stacked.rows;
        self.split = SplitRows {
            rows: stacked.split,
            of_unified: Vec::new(),
        };
        self.scroll_columns = 0;
        self.selection.clear();
        self.visual = None;
        self.pending = None;
        self.discard_armed = None;
        self.cursor = 0;
        self.rebuild_marks();
        self.rebuild_slots(cx);
        self.scroll_to_file(focus);
        // The list measures its rows on the frame after its rows change, and a
        // scroll asked for on the first frame can be lost. Asking again on the
        // next frame puts the file at the top.
        let pane = cx.entity();
        window.on_next_frame(move |_, cx| {
            pane.update(cx, |pane, cx| {
                pane.scroll_to_file(focus);
                cx.notify();
            });
        });
        cx.notify();
    }

    /// The row each file starts at in `layout`, in a stack.
    fn starts_for(&self, layout: Layout) -> &[usize] {
        match layout {
            Layout::Unified => &self.unified_starts,
            Layout::Split => &self.split_starts,
        }
    }

    /// The path of file `file` of the list: the stack's own file, or the
    /// one file the pane shows. `None` when there is none.
    fn file_path(&self, file: usize) -> Option<String> {
        match self.mode {
            Mode::ReadOnly => self.stack_files.get(file).map(|meta| meta.path.clone()),
            Mode::Working => self.path(),
        }
    }

    /// Why Open File refuses file `file`, or `None` when it may open.
    fn open_refusal(&self, file: usize) -> Option<&'static str> {
        let (deleted, binary) = match self.mode {
            Mode::ReadOnly => self.stack_files.get(file).map_or((false, false), |meta| {
                (meta.change == Change::Deleted, meta.binary)
            }),
            Mode::Working => (
                self.deleted,
                self.unstaged
                    .as_ref()
                    .or(self.staged.as_ref())
                    .is_some_and(|diff| diff.binary),
            ),
        };
        open_file_refusal(deleted, binary)
    }

    /// The new-side line of each row of the active layout.
    fn new_lines(&self) -> Vec<Option<u32>> {
        match self.layout {
            Layout::Unified => unified_new_lines(&self.rows, self.diffs()),
            Layout::Split => split_new_lines(&self.split.rows, self.diffs()),
        }
    }

    /// Open File from the keys: the file that owns the top row, at the first
    /// line in view. Nothing happens for a file that cannot open.
    pub fn open_file_at_top(&mut self, cx: &mut Context<Self>) {
        let target = open_target(
            self.starts_for(self.layout),
            &self.new_lines(),
            self.top_base(),
        );
        self.emit_open_file(target.file, target.line, cx);
    }

    /// Open File from the button of file `file`'s header: at the first line
    /// in view when the top row is in that file, else at the file's first new-side line.
    pub fn open_file_of(&mut self, file: usize, cx: &mut Context<Self>) {
        let line = file_open_line(
            self.starts_for(self.layout),
            &self.new_lines(),
            self.top_base(),
            file,
        );
        self.emit_open_file(file, line, cx);
    }

    fn emit_open_file(&self, file: usize, line: Option<u32>, cx: &mut Context<Self>) {
        if self.open_refusal(file).is_some() {
            return;
        }
        if let Some(path) = self.file_path(file) {
            cx.emit(DiffPaneEvent::OpenFile { path, line });
        }
    }

    /// The row at the top of the list. A pending scroll counts as done: its row is
    /// where the list will be. The offset is read, not the child bounds, which a
    /// uniform list does not keep.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn top_row(&self) -> usize {
        let state = self.scroll.0.borrow();
        if let Some(deferred) = state.deferred_scroll_to_item.as_ref() {
            return deferred.item_index;
        }
        let rows = -f32::from(state.base_handle.offset().y) / ROW_HEIGHT;
        rows.max(0.).floor() as usize
    }

    /// Scrolls a stacked pane so that file `file` is at the top. Strict: a header
    /// already in view still moves to the top, which a plain scroll does not do.
    fn scroll_to_file(&self, file: usize) {
        if let Some(&start) = self.starts_for(self.layout).get(file) {
            self.scroll
                .scroll_to_item_strict(self.slot_of(start), ScrollStrategy::Top);
        }
    }

    /// Next or previous file of a stack (ctrl-shift-n, ctrl-shift-p). Wraps from
    /// the last file to the first and back; see `diff_rows::step_from_top`.
    fn step_stack_file(&self, forward: bool, cx: &mut Context<Self>) {
        if self.mode != Mode::ReadOnly {
            return;
        }
        if let Some(file) = step_from_top(self.starts_for(self.layout), self.top_base(), forward) {
            self.scroll_to_file(file);
            cx.notify();
        }
    }

    /// Scrolls a stack by `rows` rows, clamped to the list. Up and Down move one
    /// row, `PageUp` and `PageDown` a page of visible rows.
    fn scroll_rows(&self, rows: isize, cx: &mut Context<Self>) {
        if self.mode != Mode::ReadOnly {
            return;
        }
        let last = self.row_count().saturating_sub(1);
        let target = self.top_row().saturating_add_signed(rows).min(last);
        self.scroll
            .scroll_to_item_strict(target, ScrollStrategy::Top);
        cx.notify();
    }

    /// Blank rows after the last row of a stacked list, so that the last file can
    /// be scrolled to the top of the page (see `diff_rows::scroll_padding`). The
    /// page's height is the window's: a taller guess only adds blank rows.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn padding_rows(&self, window: &Window) -> usize {
        if self.mode != Mode::ReadOnly {
            return 0;
        }
        let Some(&last) = self.starts_for(self.layout).last() else {
            return 0;
        };
        let visible = (f32::from(window.viewport_size().height) / ROW_HEIGHT).floor() as usize;
        scroll_padding(self.row_count().saturating_sub(self.slot_of(last)), visible)
    }

    /// The number of rows a page of the list shows, at least one.
    fn page_rows(&self) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        let rows = (f32::from(height) / ROW_HEIGHT).floor();
        #[allow(clippy::cast_possible_truncation)]
        let rows = rows as isize;
        rows.max(1)
    }

    /// Shows `side`. Selection, visual mode and a pending discard belong to the
    /// side they were made on, so they end here.
    fn select_side(&mut self, side: Side, cx: &mut Context<Self>) {
        if side == self.side {
            return;
        }
        self.side = side;
        self.rebuild_rows(cx);
        self.scroll_columns = 0;
        self.selection.clear();
        self.visual = None;
        self.pending = None;
        self.discard_armed = None;
        self.cursor = next_changed_line(&self.rows, self.diffs(), 0).unwrap_or(0);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// Rebuilds the unified rows and their split pairing for the shown side.
    /// Works out the word marks and syntax colors of every hunk on both sides.
    fn rebuild_marks(&mut self) {
        self.marks.clear();
        let mut budget = SYNTAX_LINE_LIMIT;
        for side in [Side::Unstaged, Side::Staged] {
            let diff = match side {
                Side::Unstaged => self.unstaged.as_ref(),
                Side::Staged => self.staged.as_ref(),
            };
            let Some(diff) = diff else { continue };
            for (index, hunk) in diff.hunks.iter().enumerate() {
                let path = if diff.path.is_empty() {
                    self.hunk_file
                        .get(index)
                        .and_then(|file| self.stack_files.get(*file))
                        .map_or("", |file| file.path.as_str())
                } else {
                    diff.path.as_str()
                };
                let language = (budget >= hunk.lines.len())
                    .then(|| gm_core::syntax::language_for_path(path))
                    .flatten();
                let spans = language.map(|language| {
                    budget -= hunk.lines.len();
                    diff_marks::hunk_spans(hunk, language)
                });
                let colored = spans
                    .as_ref()
                    .is_some_and(|spans| spans.iter().any(|line| !line.is_empty()));
                self.marks.insert(
                    (side, index),
                    HunkMarks {
                        words: diff_marks::word_marks(hunk),
                        spans: spans.unwrap_or_default(),
                        colored,
                    },
                );
            }
        }
    }

    /// The text of line `key` from the scrolled column, colored by syntax and with its word
    /// mark. `plain` colors the text no syntax role names.
    fn line_text(&self, key: LineKey, text: &str, plain: Hsla) -> StyledText {
        let (side, hunk_index, line_index) = key;
        let marks = self.marks.get(&(side, hunk_index));
        let spans = marks
            .and_then(|marks| marks.spans.get(line_index))
            .map_or(&[][..], Vec::as_slice);
        let word = marks
            .and_then(|marks| marks.words.get(line_index))
            .and_then(Option::as_ref);
        let plain = if marks.is_some_and(|marks| marks.colored) {
            theme::text()
        } else {
            plain
        };
        let kind = self
            .diffs()
            .hunk(side, hunk_index)
            .and_then(|hunk| hunk.lines.get(line_index))
            .map(|line| line.kind);
        // The changed words get a stronger tint and a line under them in the line's own color:
        // the tint alone stays faint so every syntax color keeps its contrast on it.
        let word = word.filter(|_| kind.is_some_and(|kind| kind != LineKind::Context));
        let (word_bg, word_line) = match kind {
            Some(LineKind::Added) => (theme::added_word_bg(), theme::added_fg()),
            _ => (theme::removed_word_bg(), theme::removed_fg()),
        };
        let mut shown = String::new();
        let mut highlights = Vec::new();
        for piece in diff_marks::line_pieces(text, self.scroll_columns, spans, word) {
            let start = shown.len();
            shown.push_str(&piece.text);
            highlights.push((
                start..shown.len(),
                HighlightStyle {
                    color: Some(piece.role.map_or(plain, theme::syntax)),
                    background_color: piece.marked.then_some(word_bg),
                    underline: piece.marked.then_some(UnderlineStyle {
                        thickness: px(1.),
                        color: Some(word_line),
                        wavy: false,
                    }),
                    ..HighlightStyle::default()
                },
            ));
        }
        StyledText::new(shown).with_highlights(highlights)
    }

    fn rebuild_rows(&mut self, cx: &App) {
        self.rebuild_marks();
        self.rows = build_rows(self.diffs(), self.side);
        self.split = split_rows(self.diffs(), self.side);
        self.rebuild_slots(cx);
    }

    /// The row the cursor is on, as an index into the list being drawn. The
    /// cursor walks the unified rows, so in the split view it is mapped to the
    /// split row that holds it.
    fn cursor_ix(&self) -> usize {
        let base = match self.layout {
            Layout::Unified => self.cursor,
            Layout::Split => self.split.of_unified.get(self.cursor).copied().unwrap_or(0),
        };
        self.slot_of(base)
    }

    /// The line the cursor is on, or `None` on a hunk header.
    fn cursor_line(&self) -> Option<LineKey> {
        match self.rows.get(self.cursor).copied() {
            Some(Row::Line {
                side,
                hunk_index,
                line_index,
            }) => Some((side, hunk_index, line_index)),
            _ => None,
        }
    }

    /// The rows of the diff in the current layout, before any thread is put among them.
    fn base_count(&self) -> usize {
        match self.layout {
            Layout::Unified => self.rows.len(),
            Layout::Split => self.split.rows.len(),
        }
    }

    /// The rows drawn: the diff's, and the threads' among them.
    fn row_count(&self) -> usize {
        if self.slots.is_empty() {
            self.base_count()
        } else {
            self.slots.len()
        }
    }

    /// Where diff row `base` is drawn.
    fn slot_of(&self, base: usize) -> usize {
        if self.slots.is_empty() {
            base
        } else {
            self.slot_of_base
                .get(base)
                .copied()
                .unwrap_or(self.slots.len() + base.saturating_sub(self.slot_of_base.len()))
        }
    }

    /// The diff row drawn at `slot`, or the one a thread drawn there is under.
    fn base_of(&self, slot: usize) -> usize {
        if self.slots.is_empty() {
            slot
        } else {
            self.base_of_slot
                .get(slot)
                .copied()
                .unwrap_or_else(|| self.base_count() + slot.saturating_sub(self.base_of_slot.len()))
        }
    }

    /// The diff row at the top of the list.
    fn top_base(&self) -> usize {
        self.base_of(self.top_row())
    }

    /// Shows the layout `layout` without saying so to the shell: used
    /// when the saved choice is loaded.
    pub fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        if layout == self.layout {
            return;
        }
        if self.mode == Mode::ReadOnly {
            // The stack keeps the file at the top: its header is where it starts in the new layout.
            let file = file_at_row(self.starts_for(self.layout), self.top_base());
            self.layout = layout;
            self.rebuild_slots(cx);
            self.scroll_to_file(file);
        } else {
            self.layout = layout;
            self.rebuild_slots(cx);
            self.scroll
                .scroll_to_item(self.cursor_ix(), ScrollStrategy::Center);
        }
        cx.notify();
    }

    /// The user picked a layout in the header: shows it and tells the shell,
    /// which saves the choice.
    fn choose_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        if !controls(self.mode).layout_selector || layout == self.layout {
            return;
        }
        self.set_layout(layout, cx);
        cx.emit(DiffPaneEvent::LayoutChosen(layout));
    }

    /// A wheel step with a sideways part moves the code of every row. The
    /// vertical part is left to the list.
    fn scroll_across(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let dx = event.delta.pixel_delta(px(ROW_HEIGHT)).x;
        if dx == px(0.) {
            return;
        }
        let max = max_scroll_columns(self.diffs(), self.side);
        self.scroll_columns = if dx < px(0.) {
            (self.scroll_columns + SCROLL_STEP).min(max)
        } else {
            self.scroll_columns.saturating_sub(SCROLL_STEP)
        };
        cx.notify();
    }

    /// The "Unified | Split" switch in the file header.
    fn layout_selector(&self, cx: &Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let selected = usize::from(self.layout == Layout::Split);
        div().flex_none().child(crate::components::segmented(
            "diff-layout",
            &["Unified", "Split"],
            selected,
            move |index, _, cx| {
                let layout = if index == 0 {
                    Layout::Unified
                } else {
                    Layout::Split
                };
                let _ = view.update(cx, |this, cx| this.choose_layout(layout, cx));
            },
        ))
    }

    /// One row of the list: a row of the diff, or of a thread under it.
    fn render_ix(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        if ix >= self.row_count() {
            // Padding past the last row (see `padding_rows`): blank, one row high.
            return div().h(px(ROW_HEIGHT)).w_full().into_any_element();
        }
        let base = match self.slots.get(ix).copied() {
            None => ix,
            Some(Slot::Base(base)) => base,
            Some(Slot::Thread { thread, part }) => return self.thread_row(ix, thread, part, cx),
        };
        match self.layout {
            Layout::Unified => self.render_row(ix, base, cx),
            Layout::Split => match self.split.rows.get(base).copied() {
                Some(SplitRow::HunkHeader { side, hunk_index }) => {
                    self.hunk_row(ix, side, hunk_index, cx)
                }
                Some(SplitRow::Pair { old, new }) => self.pair_row(ix, base, old, new, cx),
                Some(SplitRow::Banner(row)) => self.banner_row(row, cx),
                None => div().into_any_element(),
            },
        }
    }

    /// A split row: the old side's cell, a divider, the new side's cell. A side
    /// with no line is a plain panel.
    fn pair_row(
        &self,
        ix: usize,
        base: usize,
        old: Option<Cell>,
        new: Option<Cell>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Only the cell of the cursor's own line is on the cursor (a −/+ pair has two).
        let cursor = self.cursor_line();
        let marked = new.is_some_and(|cell| self.in_open_thread(cell.key));
        div()
            .group("diff-line")
            .h(px(ROW_HEIGHT))
            .w_full()
            .flex()
            .flex_row()
            .child(self.comment_gutter(ix, base, marked, cx))
            .child(self.split_cell(ix, 0, old, split_cell_on_cursor(old, cursor), cx))
            .child(self.split_cell(ix, 1, new, split_cell_on_cursor(new, cursor), cx))
            .into_any_element()
    }

    /// One cell of a split row. `which` is 0 for the old side and 1 for the new.
    /// The gutter toggles this cell's own line; the text is shifted by the
    /// shared scroll and cut at the cell's edge, with no wrap.
    fn split_cell(
        &self,
        ix: usize,
        which: usize,
        cell: Option<Cell>,
        on_cursor: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let base = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_row()
            .items_center()
            .overflow_hidden()
            .font_family(theme::code_font());
        let base = if which == 0 {
            base.border_r_1().border_color(theme::hairline())
        } else {
            base
        };
        let Some(cell) = cell else {
            return base.bg(theme::panel());
        };
        let (side, hunk_index, line_index) = cell.key;
        let Some(line) = self
            .diffs()
            .hunk(side, hunk_index)
            .and_then(|hunk| hunk.lines.get(line_index))
        else {
            return base;
        };
        let (tint, text_colour, sign) = match line.kind {
            LineKind::Added => (theme::added_bg(), theme::added_fg(), "+"),
            LineKind::Removed => (theme::removed_bg(), theme::removed_fg(), "−"),
            LineKind::Context => (theme::editor(), theme::text(), " "),
        };
        let changed = line.kind != LineKind::Context;
        let selected = self.selection.contains(cell.key);
        let background = if on_cursor { theme::cursor_row() } else { tint };
        let number = if which == 0 { line.old_no } else { line.new_no };
        let checkbox = if changed && controls(self.mode).line_selection {
            let mark = if selected {
                icon::filled(Icon::CheckSquare, icon::SMALL, theme::accent())
            } else {
                icon::view(Icon::Square, icon::SMALL, theme::muted())
            };
            div()
                .id(("diff-split-check", ix * 2 + which))
                .mx_1()
                .flex_none()
                .cursor_pointer()
                .child(mark)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_key(cell.key, cx);
                }))
                .into_any_element()
        } else {
            div().w(icon::SMALL).mx_1().flex_none().into_any_element()
        };
        let number_cell = div()
            .w(px(44.))
            .flex_none()
            .text_right()
            .text_color(theme::gutter())
            .child(number.map_or_else(String::new, |n| n.to_string()));
        base.bg(background)
            .child(number_cell)
            .child(checkbox)
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .text_color(text_colour)
                    .child(sign),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(code_with_mark(
                        self.line_text(cell.key, &line.text, text_colour),
                        line.no_newline,
                    )),
            )
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn diffs(&self) -> Diffs<'_> {
        sides(self.unstaged.as_ref(), self.staged.as_ref())
    }

    fn path(&self) -> Option<String> {
        self.unstaged
            .as_ref()
            .or(self.staged.as_ref())
            .map(|diff| diff.path.clone())
    }

    fn hunk_id(&self, side: Side, hunk_index: usize) -> Option<gm_schema::HunkId> {
        self.diffs()
            .hunk(side, hunk_index)
            .map(|hunk| hunk.id.clone())
    }

    /// Moves the cursor. In visual mode the selection becomes the base plus
    /// the changed lines between the anchor and the cursor.
    fn move_cursor(&mut self, row: usize, cx: &mut Context<Self>) {
        self.cursor = row;
        if let Some(visual) = &self.visual {
            let range = changed_keys_between(&self.rows, self.diffs(), visual.anchor, row);
            self.selection = Selection::with_range(&visual.base, range);
        }
        self.scroll
            .scroll_to_item(self.cursor_ix(), ScrollStrategy::Center);
        cx.notify();
    }

    fn step_changed(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.pending = None;
        let target = if forward {
            next_changed_line(&self.rows, self.diffs(), self.cursor)
        } else {
            prev_changed_line(&self.rows, self.diffs(), self.cursor)
        };
        if let Some(row) = target {
            self.move_cursor(row, cx);
        }
    }

    fn step_hunk(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.pending = None;
        let target = if forward {
            next_hunk_header(&self.rows, self.cursor)
        } else {
            prev_hunk_header(&self.rows, self.cursor)
        };
        if let Some(row) = target {
            self.move_cursor(row, cx);
        }
    }

    /// Toggles one changed line. Leaves visual mode.
    fn toggle_key(&mut self, key: LineKey, cx: &mut Context<Self>) {
        if !controls(self.mode).line_selection {
            return;
        }
        self.pending = None;
        self.visual = None;
        let diffs = sides(self.unstaged.as_ref(), self.staged.as_ref());
        self.selection.toggle_line(diffs, key);
        cx.notify();
    }

    fn toggle_at_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(Row::Line {
            side,
            hunk_index,
            line_index,
        }) = self.rows.get(self.cursor).copied()
        {
            self.toggle_key((side, hunk_index, line_index), cx);
        } else {
            self.pending = None;
            self.visual = None;
            cx.notify();
        }
    }

    /// Emits a chunk action for one hunk of `side`.
    fn run_chunk(&mut self, action: Action, side: Side, hunk_index: usize, cx: &mut Context<Self>) {
        if !controls(self.mode).chunk_actions {
            return;
        }
        self.pending = None;
        let (Some(path), Some(hunk)) = (self.path(), self.hunk_id(side, hunk_index)) else {
            return;
        };
        let args = Args::Chunk {
            path,
            hunk,
            side: side.diff_side(),
        };
        cx.emit(DiffPaneEvent::Chunk { action, args });
    }

    /// Stage (unstaged side) or unstage (staged side) the hunk under the cursor.
    fn chunk_action_at_cursor(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        let Some((side, hunk_index)) = self.rows.get(self.cursor).and_then(|row| row.hunk()) else {
            cx.notify();
            return;
        };
        self.run_chunk(chunk_toggle(side), side, hunk_index, cx);
    }

    /// Stages or unstages the selected lines, one event per hunk, applying the
    /// two-press rule to a split pair.
    fn apply_lines(&mut self, action: Apply, cx: &mut Context<Self>) {
        if !controls(self.mode).line_selection {
            return;
        }
        let side = match action {
            Apply::Stage => Side::Unstaged,
            Apply::Unstage => Side::Staged,
        };
        let (splits, path, groups) = {
            let diffs = sides(self.unstaged.as_ref(), self.staged.as_ref());
            let splits = !split_pairs(diffs, &self.selection, side).is_empty();
            (
                splits,
                self.path(),
                self.selection.selected_lines_by_hunk(side),
            )
        };
        let (outcome, pending) = press(self.pending, action, splits);
        self.pending = pending;
        if let (Press::Apply, Some(path)) = (outcome, path) {
            {
                for (hunk_index, lines) in groups {
                    let Some(hunk) = self.hunk_id(side, hunk_index) else {
                        continue;
                    };
                    let target = StageTarget::Lines {
                        path: path.clone(),
                        hunk,
                        lines,
                    };
                    let event = match action {
                        Apply::Stage => DiffPaneEvent::Stage(target),
                        Apply::Unstage => DiffPaneEvent::Unstage(target),
                    };
                    cx.emit(event);
                }
            }
        }
        cx.notify();
    }

    /// Escape in a read-only pane goes back to the commit view.
    fn leave_commit(&self, cx: &mut Context<Self>) {
        if self.mode == Mode::ReadOnly {
            cx.emit(DiffPaneEvent::LeaveCommit);
        }
    }

    /// Escape ends a pending discard or visual mode first, then clears the selection.
    fn escape(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        if self.discard_armed.take().is_none() && self.visual.take().is_none() {
            self.selection.clear();
        }
        cx.notify();
    }

    fn toggle_visual(&mut self, cx: &mut Context<Self>) {
        if !controls(self.mode).line_selection {
            return;
        }
        self.pending = None;
        if self.visual.take().is_none() {
            let base = self.selection.clone();
            let range = changed_keys_between(&self.rows, self.diffs(), self.cursor, self.cursor);
            self.selection = Selection::with_range(&base, range);
            self.visual = Some(Visual {
                anchor: self.cursor,
                base,
            });
        }
        cx.notify();
    }

    fn placeholder(&self) -> Option<&'static str> {
        if !self.rows.is_empty() {
            return None;
        }
        if self.path().is_none() {
            return Some("Select a file to see its diff.");
        }
        // A stack has rows whenever it lists a file, so no rows means no files.
        if self.mode == Mode::ReadOnly {
            return Some("This commit changes no files.");
        }
        let binary = self.unstaged.as_ref().is_some_and(|d| d.binary)
            || self.staged.as_ref().is_some_and(|d| d.binary);
        Some(match (binary, self.side) {
            (true, _) => "Binary file (n/a)",
            (false, Side::Unstaged) => "No unstaged changes",
            (false, Side::Staged) => "No staged changes",
        })
    }

    /// One row: the file's path, its `+ − · chunks` counts, and on the right the
    /// Open File and comment buttons and the side and layout switches. On a narrow
    /// pane the right-hand controls wrap to a second line under the path, so the
    /// path keeps its room; the path only ellipsises when it alone does not fit.
    fn file_header(&self, cx: &Context<Self>) -> Option<Div> {
        let path = self.path()?;
        let hunks = hunks_of(match self.side {
            Side::Unstaged => self.unstaged.as_ref(),
            Side::Staged => self.staged.as_ref(),
        });
        let (added, removed) = change_counts(hunks);
        let row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .bg(theme::panel())
            .border_b_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .min_w(px(0.))
                    .child(
                        div()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(theme::code_font())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(path),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(theme::muted())
                            .child(header_counts(hunks.len(), added, removed)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(self.open_file_control(0, cx))
                    .children(
                        controls(self.mode)
                            .side_selector
                            .then(|| self.side_selector(cx)),
                    )
                    .children(
                        (controls(self.mode).layout_selector && self.layout_switch)
                            .then(|| self.layout_selector(cx)),
                    ),
            );
        Some(row)
    }

    /// The two-way switch "Staged | Unstaged".
    fn side_selector(&self, cx: &Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let selected = usize::from(self.side == Side::Unstaged);
        div().flex_none().child(crate::components::segmented(
            "diff-side",
            &["Staged", "Unstaged"],
            selected,
            move |index, _, cx| {
                let side = if index == 0 {
                    Side::Staged
                } else {
                    Side::Unstaged
                };
                let _ = view.update(cx, |this, cx| this.select_side(side, cx));
            },
        ))
    }

    /// The bar at the bottom of the pane while the selection splits a pair.
    /// "Select the pair" adds the missing half of each split pair.
    fn warning_bar(&self, cx: &Context<Self>) -> Option<Div> {
        let diffs = self.diffs();
        let splits = split_pairs(diffs, &self.selection, Side::Unstaged).len()
            + split_pairs(diffs, &self.selection, Side::Staged).len();
        if splits == 0 {
            return None;
        }
        let hint = self
            .pending
            .map(|_| "Press the same key again to apply anyway.");
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_2()
                .bg(theme::warn_bg())
                .text_color(theme::warn_fg())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon::view(Icon::Warning, icon::SMALL, theme::warn_fg()))
                        // A flexible box lets the text wrap inside the pane's width.
                        .child(div().flex_1().min_w(px(0.)).child(PAIR_WARNING))
                        .child(
                            chunk_button("select-pair", "Select the pair", true, theme::warn_fg())
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.select_pairs(cx);
                                })),
                        ),
                )
                .children(hint.map(|text| div().child(text))),
        )
    }

    /// Adds the missing half of every split pair, so the selection splits none.
    /// Ends a pending two-press apply, since the selection it warned about is gone.
    fn select_pairs(&mut self, cx: &mut Context<Self>) {
        let diffs = sides(self.unstaged.as_ref(), self.staged.as_ref());
        complete_pairs(diffs, &mut self.selection);
        // Visual mode would rebuild the selection from its range on the next move and split
        // the pair again, so it ends here and the completed selection stays.
        self.visual = None;
        self.pending = None;
        cx.notify();
    }

    /// A hunk's header row: its text, its line count, and on the right the chunk
    /// buttons. Discard asks first, inline in this row.
    fn hunk_row(
        &self,
        ix: usize,
        side: Side,
        hunk_index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let diffs = self.diffs();
        let Some(hunk) = diffs.hunk(side, hunk_index) else {
            return div().into_any_element();
        };
        let (selected, total) = hunk_selection_count(diffs, &self.selection, side, hunk_index);
        let background = if ix == self.cursor_ix() {
            theme::cursor_row()
        } else {
            theme::hunk_header_bg()
        };
        let buttons = match self.discard_armed {
            Some(armed) if armed == hunk_index => div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_color(theme::removed_fg())
                        .child("Discard this chunk?"),
                )
                .child(
                    chunk_button(("chunk-confirm", ix), "Discard", true, theme::removed_fg())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.discard_armed = None;
                            this.run_chunk(Action::DiscardChunk, Side::Unstaged, hunk_index, cx);
                        })),
                )
                .child(
                    chunk_button(("chunk-cancel", ix), "Cancel", true, theme::text()).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.discard_armed = None;
                            cx.notify();
                        }),
                    ),
                ),
            _ => {
                // Discard is for unstaged chunks only: on the staged side the
                // button is shown, muted, and does nothing.
                let discard_enabled = side == Side::Unstaged;
                let discard = chunk_button(
                    ("chunk-discard", ix),
                    "Discard Chunk",
                    discard_enabled,
                    if discard_enabled {
                        theme::text()
                    } else {
                        theme::muted()
                    },
                );
                let discard = if discard_enabled {
                    discard.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.discard_armed = Some(hunk_index);
                        cx.notify();
                    }))
                } else {
                    discard
                };
                let stage_label = chunk_label(side);
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(discard)
                    .child(
                        chunk_button(("chunk-stage", ix), stage_label, true, theme::text())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.run_chunk(chunk_toggle(side), side, hunk_index, cx);
                            })),
                    )
            }
        };
        div()
            .h(px(ROW_HEIGHT))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .bg(background)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_color(theme::muted())
                    .child(hunk_header_text(hunk)),
            )
            .children(controls(self.mode).line_selection.then(|| {
                div()
                    .flex_none()
                    .text_color(theme::muted())
                    .child(format!("{selected} of {total} lines"))
            }))
            .children(controls(self.mode).chunk_actions.then_some(buttons))
            .into_any_element()
    }

    fn line_row(&self, ix: usize, base: usize, key: LineKey, cx: &mut Context<Self>) -> AnyElement {
        let (side, hunk_index, line_index) = key;
        let Some(line) = self
            .diffs()
            .hunk(side, hunk_index)
            .and_then(|hunk| hunk.lines.get(line_index))
        else {
            return div().into_any_element();
        };
        let (tint, text_colour, sign) = match line.kind {
            LineKind::Added => (theme::added_bg(), theme::added_fg(), "+"),
            LineKind::Removed => (theme::removed_bg(), theme::removed_fg(), "−"),
            LineKind::Context => (theme::editor(), theme::text(), " "),
        };
        let changed = line.kind != LineKind::Context;
        let selected = self.selection.contains((side, hunk_index, line_index));
        let background = if ix == self.cursor_ix() {
            theme::cursor_row()
        } else {
            tint
        };
        let number = |n: Option<u32>| {
            div()
                .w(px(44.))
                .flex_none()
                .text_right()
                .text_color(theme::gutter())
                .child(n.map_or_else(String::new, |n| n.to_string()))
        };
        let checkbox = if changed && controls(self.mode).line_selection {
            let mark = if selected {
                icon::filled(Icon::CheckSquare, icon::SMALL, theme::accent())
            } else {
                icon::view(Icon::Square, icon::SMALL, theme::muted())
            };
            div()
                .id(("diff-check", ix))
                .mx_1()
                .flex_none()
                .cursor_pointer()
                .child(mark)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_key((side, hunk_index, line_index), cx);
                }))
                .into_any_element()
        } else {
            div().w(icon::SMALL).mx_1().flex_none().into_any_element()
        };
        let marked = self.in_open_thread(key);
        div()
            .group("diff-line")
            .h(px(ROW_HEIGHT))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .bg(background)
            .font_family(theme::code_font())
            .child(self.comment_gutter(ix, base, marked, cx))
            .child(number(line.old_no))
            .child(number(line.new_no))
            .child(checkbox)
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .text_color(text_colour)
                    .child(sign),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(code_with_mark(
                        self.line_text(key, &line.text, text_colour),
                        line.no_newline,
                    )),
            )
            .into_any_element()
    }

    /// The diff row `row` (an index into `rows`), drawn as entry `ix`.
    fn render_row(&self, ix: usize, row: usize, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(row).copied() {
            Some(Row::HunkHeader { side, hunk_index }) => self.hunk_row(ix, side, hunk_index, cx),
            Some(Row::Line {
                side,
                hunk_index,
                line_index,
            }) => self.line_row(ix, row, (side, hunk_index, line_index), cx),
            Some(row @ (Row::FileHeader { .. } | Row::Notice { .. } | Row::MoreFiles { .. })) => {
                self.banner_row(row, cx)
            }
            None => div().into_any_element(),
        }
    }

    /// A row of a stack that is not a diff line (H4c): a file's header, a notice,
    /// or the count of files past the limit. Each is one list row high.
    fn banner_row(&self, row: Row, cx: &Context<Self>) -> AnyElement {
        match row {
            Row::FileHeader { file } => self.file_row(file, cx),
            Row::Notice { notice, .. } => text_row(&notice_text(notice), theme::muted()),
            Row::MoreFiles { count } => text_row(
                &format!("and {count} more files, not shown."),
                theme::muted(),
            ),
            Row::HunkHeader { .. } | Row::Line { .. } => div().into_any_element(),
        }
    }

    /// A file's header in a stack: its change letter, path (old → new for a
    /// rename) and `+ −` counts.
    fn file_row(&self, file: usize, cx: &Context<Self>) -> AnyElement {
        let Some(meta) = self.stack_files.get(file) else {
            return div().into_any_element();
        };
        div()
            .h(px(ROW_HEIGHT))
            .w_full()
            .px_3()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .min_w(px(0.))
            .bg(theme::panel())
            .border_b_1()
            .border_color(theme::hairline())
            .child(
                div()
                    .w(px(16.))
                    .flex_none()
                    .text_center()
                    .font_family(theme::code_font())
                    .text_color(change_color(meta.change))
                    .child(change_letter(meta.change).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(theme::code_font())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(path_label(meta)),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_color(theme::muted())
                    .child(file_counts(meta)),
            )
            .child(self.open_file_control(file, cx))
            .into_any_element()
    }

    /// The Open File button of file `file`'s header. A file that cannot
    /// open shows its reason in muted text, and the button is disabled.
    fn open_file_control(&self, file: usize, cx: &Context<Self>) -> AnyElement {
        let refusal = self.open_refusal(file);
        let button = chunk_button(
            ("open-file", file),
            "Open File",
            refusal.is_none(),
            if refusal.is_some() {
                theme::muted()
            } else {
                theme::text()
            },
        );
        let button = match refusal {
            Some(_) => button.into_any_element(),
            None => button
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.open_file_of(file, cx);
                }))
                .into_any_element(),
        };
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .children(refusal.map(|reason| {
                div()
                    .whitespace_nowrap()
                    .text_color(theme::muted())
                    .child(reason)
            }))
            .child(button)
            .into_any_element()
    }

    /// The header above a stack: how many files it lists, and the layout switch.
    fn stack_header(&self, cx: &Context<Self>) -> Div {
        let count = self.stack_files.len();
        let label = match (count, self.stack_more > 0) {
            (1, false) => "1 file".to_owned(),
            (count, false) => format!("{count} files"),
            (count, true) => format!("First {count} files"),
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .bg(theme::panel())
            .border_b_1()
            .border_color(theme::hairline())
            .child(div().text_color(theme::muted()).child(label))
            .when(self.layout_switch, |row| {
                row.child(self.layout_selector(cx))
            })
    }

    fn list(&self, cx: &mut Context<Self>, padding: usize) -> AnyElement {
        uniform_list(
            "diff-rows",
            self.row_count() + padding,
            cx.processor(
                |this: &mut DiffPane,
                 range: Range<usize>,
                 _window: &mut Window,
                 cx: &mut Context<DiffPane>| {
                    range.map(|ix| this.render_ix(ix, cx)).collect::<Vec<_>>()
                },
            ),
        )
        .track_scroll(&self.scroll)
        .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
            this.scroll_across(event, cx);
        }))
        .flex_1()
        .min_h(px(0.))
        .into_any_element()
    }
}

/// Review comments in the pane: the threads under the lines they end on, and the lines a
/// comment can be written on.
impl DiffPane {
    /// The threads of the repository, and which lines here are the working tree's. The rows are
    /// laid out again.
    pub fn set_review(
        &mut self,
        review: &[PlacedThread],
        scope: ReviewScope,
        cx: &mut Context<Self>,
    ) {
        if self.review == review && self.review_scope == scope {
            return;
        }
        let top = self.top_base();
        self.review = review.to_vec();
        self.review_scope = scope;
        self.rebuild_slots(cx);
        // The row at the top stays at the top: a thread written above it does not move it.
        if self.row_count() > 0 {
            self.scroll
                .scroll_to_item_strict(self.slot_of(top), ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// The working tree's file, line number and text of diff row `base` of the layout, when the
    /// row is a line of the working tree as it is (see `ReviewScope`). A removed line is not.
    fn base_line(&self, base: usize) -> Option<(String, u32, &str)> {
        let key = match self.layout {
            Layout::Unified => match self.rows.get(base).copied()? {
                Row::Line {
                    side,
                    hunk_index,
                    line_index,
                } => (side, hunk_index, line_index),
                _ => return None,
            },
            Layout::Split => match self.split.rows.get(base).copied()? {
                SplitRow::Pair {
                    new: Some(cell), ..
                } => cell.key,
                _ => return None,
            },
        };
        self.key_line(key)
    }

    /// The working tree's file, line number and text of line `key`, as `base_line` says.
    fn key_line(&self, key: LineKey) -> Option<(String, u32, &str)> {
        let (side, hunk_index, line_index) = key;
        let line = self.diffs().hunk(side, hunk_index)?.lines.get(line_index)?;
        if line.kind == LineKind::Removed {
            return None;
        }
        let path = self.worktree_path(side, hunk_index)?;
        Some((path, line.new_no?, line.text.as_str()))
    }

    /// The path of the file hunk `hunk_index` of `side` is in, when its new side is the working
    /// tree's.
    fn worktree_path(&self, side: Side, hunk_index: usize) -> Option<String> {
        match (&self.review_scope, self.mode) {
            (ReviewScope::Working, Mode::Working) => {
                let in_worktree =
                    side == Side::Unstaged || hunks_of(self.unstaged.as_ref()).is_empty();
                in_worktree.then(|| self.path()).flatten()
            }
            (ReviewScope::Files(paths), Mode::ReadOnly) => {
                let file = *self.hunk_file.get(hunk_index)?;
                let path = &self.stack_files.get(file)?.path;
                paths.contains(path).then(|| path.clone())
            }
            _ => None,
        }
    }

    /// Lays the rows out again: each thread right under the line it ends on, folded to its
    /// header when it is folded, its text cut to the width of the list.
    fn rebuild_slots(&mut self, cx: &App) {
        self.slots.clear();
        self.slot_of_base.clear();
        self.base_of_slot.clear();
        if self.review.is_empty() || self.review_scope == ReviewScope::Off {
            return;
        }
        let width = if self.wrap_width > px(0.) {
            self.wrap_width
        } else {
            px(FALLBACK_WRAP)
        };
        let text_width = (width - px(THREAD_INSET + 2. * THREAD_PADDING + 16.)).max(px(120.));
        let mut wrapper = cx
            .text_system()
            .line_wrapper(font(theme::ui_font()), px(TEXT_SIZE));
        let mut wrap = |line: &str| -> Vec<usize> {
            wrapper
                .wrap_line(
                    &[gpui::LineFragment::text(line)],
                    text_width,
                    gpui::IndentAdjustment::NoIndent,
                )
                .map(|boundary| boundary.ix)
                .collect()
        };
        let mut slots = Vec::new();
        let mut slot_of_base = Vec::with_capacity(self.base_count());
        let mut base_of_slot = Vec::new();
        let mut any = false;
        for base in 0..self.base_count() {
            slot_of_base.push(slots.len());
            base_of_slot.push(base);
            slots.push(Slot::Base(base));
            let Some((path, line, text)) = self.base_line(base) else {
                continue;
            };
            let ending: Vec<u64> =
                gm_view::review::ending_on(&self.review, &path, line, text, true)
                    .iter()
                    .map(|placed| placed.thread.id)
                    .collect();
            for id in ending {
                let Some(index) = self.review.iter().position(|p| p.thread.id == id) else {
                    continue;
                };
                let placed = &self.review[index];
                let folded = gm_view::review::starts_folded(placed) != self.toggled.contains(&id);
                for part in gm_view::review::thread_parts(placed, folded, &mut wrap) {
                    base_of_slot.push(base);
                    slots.push(Slot::Thread {
                        thread: index,
                        part,
                    });
                    any = true;
                }
            }
        }
        if any {
            self.slots = slots;
            self.slot_of_base = slot_of_base;
            self.base_of_slot = base_of_slot;
        }
    }

    /// The list was drawn at `width`: the threads' text is cut to it again when it changed.
    fn follow_width(&mut self, cx: &mut Context<Self>) {
        let width = self.scroll.0.borrow().base_handle.bounds().size.width;
        if width <= px(0.) || (width - self.wrap_width).abs() < px(1.) {
            return;
        }
        self.wrap_width = width;
        if !self.review.is_empty() && self.review_scope != ReviewScope::Off {
            self.rebuild_slots(cx);
            cx.notify();
        }
    }

    /// Folds or unfolds a thread's rows under its header.
    fn toggle_thread(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.toggled.remove(&id) {
            self.toggled.insert(id);
        }
        self.rebuild_slots(cx);
        cx.notify();
    }

    /// The lines a new comment goes on, from the Working Copy's keys: the working tree's lines
    /// among the selected ones, else the line under the cursor. A removed line comments on the
    /// line after it that is still in the file, else the one before it.
    fn comment_target(&self) -> Option<Args> {
        let mut keys: Vec<LineKey> = self.selection.keys().collect();
        if keys.is_empty() {
            keys.extend(self.cursor_line());
        }
        let numbers: Vec<(String, u32)> = keys
            .into_iter()
            .filter_map(|key| self.nearest_line(key))
            .collect();
        let (path, _) = numbers.first()?.clone();
        let start = numbers.iter().map(|(_, n)| *n).min()?;
        let end = numbers.iter().map(|(_, n)| *n).max()?;
        Some(self.lines_args(&path, start, end))
    }

    /// The working tree's line `key` is, or the nearest one in its hunk for a removed line.
    fn nearest_line(&self, key: LineKey) -> Option<(String, u32)> {
        let (side, hunk_index, line_index) = key;
        let hunk = self.diffs().hunk(side, hunk_index)?;
        let after = (line_index..hunk.lines.len()).map(|i| (side, hunk_index, i));
        let before = (0..line_index).rev().map(|i| (side, hunk_index, i));
        after
            .chain(before)
            .find_map(|candidate| self.key_line(candidate))
            .map(|(path, number, _)| (path, number))
    }

    /// The target of a comment on lines `start..=end` of `path`, with their text as the diff
    /// shows it.
    fn lines_args(&self, path: &str, start: u32, end: u32) -> Args {
        let diffs = self.diffs();
        let mut quote: Vec<(u32, String)> = [Side::Unstaged, Side::Staged]
            .into_iter()
            .flat_map(|side| diffs.hunks(side).iter().enumerate().map(move |h| (side, h)))
            .filter(|(side, (hunk_index, _))| {
                self.worktree_path(*side, *hunk_index).as_deref() == Some(path)
            })
            .flat_map(|(_, (_, hunk))| hunk.lines.iter())
            .filter(|line| line.kind != LineKind::Removed)
            .filter_map(|line| {
                let number = line.new_no?;
                (start..=end)
                    .contains(&number)
                    .then(|| (number, line.text.clone()))
            })
            .collect();
        quote.sort_by_key(|(number, _)| *number);
        quote.dedup_by_key(|(number, _)| *number);
        Args::Lines {
            path: path.to_owned(),
            start,
            end,
            quote: quote.into_iter().map(|(_, text)| text).collect(),
        }
    }

    /// The comment key: the box opens on the selected lines or the cursor's.
    fn comment_at_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(args) = self.comment_target() {
            cx.emit(DiffPaneEvent::Run {
                action: Action::CommentOnLines,
                args,
            });
        }
    }

    /// The comment button of diff row `base`: the box opens on its line.
    fn comment_on_base(&mut self, base: usize, cx: &mut Context<Self>) {
        if let Some((path, line, _)) = self.base_line(base) {
            let args = self.lines_args(&path, line, line);
            cx.emit(DiffPaneEvent::Run {
                action: Action::CommentOnLines,
                args,
            });
        }
    }

    /// Whether line `key` is in a thread that is not resolved: its row is marked.
    fn in_open_thread(&self, key: LineKey) -> bool {
        if self.review.is_empty() {
            return false;
        }
        self.key_line(key).is_some_and(|(path, number, _)| {
            gm_view::review::on_line(&self.review, &path, number, false)
                .next()
                .is_some()
        })
    }

    /// The narrow column before a line's numbers when comments show here: a bar on a line a
    /// thread that is not resolved is on, and a comment button, shown under the pointer, on a
    /// line of the working tree.
    fn comment_gutter(
        &self,
        ix: usize,
        base: usize,
        marked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.review_scope == ReviewScope::Off {
            return div().into_any_element();
        }
        let slot = div()
            .w(px(18.))
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .when(marked, |slot| {
                slot.border_l_2().border_color(theme::accent())
            });
        if self.base_line(base).is_none() {
            return slot.into_any_element();
        }
        slot.child(
            div()
                .id(("diff-comment", ix))
                .invisible()
                .group_hover("diff-line", gpui::Styled::visible)
                .cursor_pointer()
                .child(icon::view(Icon::Comment, icon::SMALL, theme::accent()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.comment_on_base(base, cx);
                })),
        )
        .into_any_element()
    }

    /// One row of thread `thread` (an index into `review`).
    fn thread_row(
        &self,
        ix: usize,
        thread: usize,
        part: ThreadPart,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(placed) = self.review.get(thread) else {
            return div().h(px(ROW_HEIGHT)).into_any_element();
        };
        let content = match part {
            ThreadPart::Header => return self.thread_header(ix, placed, cx),
            ThreadPart::Changed => div()
                .text_color(theme::muted())
                .child("Its lines changed since the comment was written:"),
            ThreadPart::Was(index) => code_line(
                "−",
                placed.thread.anchor.lines.get(index),
                theme::removed_fg(),
            ),
            ThreadPart::Now(index) => code_line("+", placed.now.get(index), theme::added_fg()),
            ThreadPart::Author(message) => {
                let Some((author, at, _)) = gm_view::review::message(placed, message) else {
                    return div().h(px(ROW_HEIGHT)).into_any_element();
                };
                let agent = gm_view::review::is_agent(author);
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
                            .text_color(theme::muted())
                            .child(gm_view::time::relative_time(unix_now(), at)),
                    )
            }
            ThreadPart::Text {
                message,
                start,
                end,
            } => {
                let text = gm_view::review::message(placed, message)
                    .and_then(|(_, _, body)| body.get(start..end))
                    .unwrap_or_default();
                div().child(text.to_owned())
            }
        };
        thread_card(
            state_colour(placed),
            content
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap(),
        )
        .into_any_element()
    }

    /// A thread's header: its state, the lines it is on, how many messages, and its actions.
    fn thread_header(
        &self,
        ix: usize,
        placed: &PlacedThread,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = placed.thread.id;
        let folded = gm_view::review::starts_folded(placed) != self.toggled.contains(&id);
        let resolved = placed.thread.status == ReviewStatus::Resolved;
        let lines = match placed.placement.lines() {
            Some((start, end)) if start == end => format!("Line {start}"),
            Some((start, end)) => format!("Lines {start}–{end}"),
            None => "Outdated".to_owned(),
        };
        let messages = placed.thread.replies.len() + 1;
        let count = if messages == 1 {
            "1 comment".to_owned()
        } else {
            format!("{messages} comments")
        };
        let run = |action: Action, label: &'static str, key: &'static str| {
            chunk_button((key, ix), label, true, theme::text()).on_click(cx.listener(
                move |_, _: &ClickEvent, _, cx| {
                    cx.emit(DiffPaneEvent::Run {
                        action,
                        args: Args::Thread(id),
                    });
                },
            ))
        };
        let actions = div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .when(!resolved, |row| {
                row.child(run(Action::ReplyToComment, "Reply", "thread-reply"))
                    .child(run(Action::ResolveComment, "Resolve", "thread-resolve"))
            })
            .when(resolved, |row| {
                row.child(run(Action::ReopenComment, "Reopen", "thread-reopen"))
            });
        let caret = if folded {
            Icon::CaretRight
        } else {
            Icon::CaretDown
        };
        let fold = div()
            .id(("thread-fold", ix))
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .cursor_pointer()
            .child(icon::view(caret, icon::SMALL, theme::muted()))
            .child(icon::view(
                state_icon(placed),
                icon::SMALL,
                state_colour(placed),
            ))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(lines))
            .child(div().text_color(theme::muted()).child(format!("· {count}")))
            .child(tag(state_label(placed), state_colour(placed)))
            .when(folded, |row| {
                row.child(
                    div()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_color(theme::muted())
                        .child(first_line(&placed.thread.body)),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_thread(id, cx);
            }));
        let row = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(fold)
            .child(actions);
        thread_card(state_colour(placed), row).into_any_element()
    }
}

/// The frame of one row of a thread: set in from the left, on the panel colour, with a bar in
/// the colour of its state. The row's content goes in it.
fn thread_card(colour: Hsla, content: impl IntoElement) -> Div {
    div()
        .h(px(ROW_HEIGHT))
        .w_full()
        .pl(px(THREAD_INSET))
        .pr(px(16.))
        .child(
            div()
                .size_full()
                .px(px(THREAD_PADDING))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .overflow_hidden()
                .bg(theme::panel())
                .border_l_2()
                .border_color(colour)
                .font_family(theme::ui_font())
                .child(content),
        )
}

/// The text size of the pane (`text_sm`), which a thread's text is cut to fit.
const TEXT_SIZE: f32 = 14.;

/// Now, in Unix seconds, for the relative time of a message.
pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .unwrap_or(0)
}

/// The word with its first letter in capitals: `You`, `Claude`.
pub(crate) fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The first line of a text, for a folded thread.
fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_owned()
}

/// The state of a thread as its header says it.
pub(crate) fn state_label(placed: &PlacedThread) -> &'static str {
    match gm_view::review::state_word(placed) {
        "asked" => "Asked",
        "handled" => "Handled",
        "resolved" => "Resolved",
        _ => "Open",
    }
}

/// The colour of a thread's state: what waits for the person stands out, resolved is quiet.
pub(crate) fn state_colour(placed: &PlacedThread) -> Hsla {
    match (placed.thread.status, gm_view::review::turn(placed)) {
        (ReviewStatus::Resolved, _) => theme::muted(),
        (ReviewStatus::Handled, _) => theme::added_fg(),
        (_, Turn::Waiting) => theme::warn_fg(),
        _ => theme::accent(),
    }
}

/// The icon of a thread's state, as the terminal companion has it.
pub(crate) fn state_icon(placed: &PlacedThread) -> Icon {
    match gm_view::review::state_word(placed) {
        "asked" => Icon::Question,
        "handled" => Icon::Check,
        "resolved" => Icon::CheckCircle,
        _ => Icon::Comment,
    }
}

/// A small word in a rounded outline: a thread's state, or `Agent`.
pub(crate) fn tag(text: &'static str, colour: Hsla) -> Div {
    div()
        .flex_none()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(colour)
        .text_xs()
        .text_color(colour)
        .child(text)
}

/// A line of code a thread quotes, with its sign.
fn code_line(sign: &'static str, text: Option<&String>, colour: Hsla) -> Div {
    div()
        .flex()
        .flex_row()
        .gap_2()
        .font_family(theme::code_font())
        .text_color(colour)
        .child(sign)
        .child(text.cloned().unwrap_or_default())
}

/// A list row of plain text, one row high.
fn text_row(text: &str, colour: Hsla) -> AnyElement {
    div()
        .h(px(ROW_HEIGHT))
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(colour)
        .child(text.to_owned())
        .into_any_element()
}

/// A line's text, then git's no-newline mark after it in muted colour when the
/// line has no newline at the end of its file. The text is not cut short by the
/// mark: both are kept on one line and the cell clips the end.
fn code_with_mark(text: StyledText, no_newline: bool) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(div().flex_none().child(text))
        .when(no_newline, |row| {
            row.child(
                div()
                    .flex_none()
                    .ml_2()
                    .text_color(theme::muted())
                    .child(no_newline_mark(true)),
            )
        })
}

/// The stage or unstage action for a chunk of `side`.
fn chunk_toggle(side: Side) -> Action {
    match side {
        Side::Unstaged => Action::StageChunk,
        Side::Staged => Action::UnstageChunk,
    }
}

fn chunk_label(side: Side) -> &'static str {
    match side {
        Side::Unstaged => "Stage Chunk",
        Side::Staged => "Unstage Chunk",
    }
}

/// "+3 −4 · 2 chunks", with the singular for one chunk. With no chunks it is
/// just "+0 −0".
fn header_counts(chunks: usize, added: usize, removed: usize) -> String {
    let counts = format!("+{added} −{removed}");
    match chunks {
        0 => counts,
        1 => format!("{counts} · 1 chunk"),
        many => format!("{counts} · {many} chunks"),
    }
}

/// A small outlined button for a chunk header.
fn chunk_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    enabled: bool,
    text: gpui::Hsla,
) -> gpui::component::button::Button {
    use crate::components::Disableable as _;
    crate::components::inline_action(id, label, text).disabled(!enabled)
}

/// Binds the pane's keys; called once at startup.
pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys(key_bindings());
    cx.bind_keys(read_only_key_bindings());
}

/// The bindings of the Working Copy diff, from `WORKING_KEYS`.
fn key_bindings() -> Vec<KeyBinding> {
    table_bindings(&WORKING_KEYS, CONTEXT)
}

/// The bindings of a read-only pane, from `COMMIT_KEYS`. Only navigation is
/// bound: no key here reaches a stage, unstage or discard action, because none of
/// them is bound in this context.
fn read_only_key_bindings() -> Vec<KeyBinding> {
    table_bindings(&COMMIT_KEYS, CONTEXT_READ_ONLY)
}

fn table_bindings(table: &[KeyRow], context: &'static str) -> Vec<KeyBinding> {
    table
        .iter()
        .map(|row| binding(row.action, row.keys, context))
        .collect()
}

/// One binding: the action named in a table row, on its keystroke, in `context`.
fn binding(action: &str, keys: &'static str, context: &'static str) -> KeyBinding {
    let context = Some(context);
    match action {
        "PrevChangedLine" => crate::key_binding::bind(keys, PrevChangedLine, context),
        "NextChangedLine" => crate::key_binding::bind(keys, NextChangedLine, context),
        "NextHunk" => crate::key_binding::bind(keys, NextHunk, context),
        "PrevHunk" => crate::key_binding::bind(keys, PrevHunk, context),
        "ToggleLine" => crate::key_binding::bind(keys, ToggleLine, context),
        "ToggleVisual" => crate::key_binding::bind(keys, ToggleVisual, context),
        "StageHunkUnderCursor" => crate::key_binding::bind(keys, StageHunkUnderCursor, context),
        "StageSelectedLines" => crate::key_binding::bind(keys, StageSelectedLines, context),
        "UnstageSelectedLines" => crate::key_binding::bind(keys, UnstageSelectedLines, context),
        "ClearSelection" => crate::key_binding::bind(keys, ClearSelection, context),
        "NextFile" => crate::key_binding::bind(keys, NextFile, context),
        "PrevFile" => crate::key_binding::bind(keys, PrevFile, context),
        "OpenFileAtTop" => crate::key_binding::bind(keys, OpenFileAtTop, context),
        "ScrollLineUp" => crate::key_binding::bind(keys, ScrollLineUp, context),
        "ScrollLineDown" => crate::key_binding::bind(keys, ScrollLineDown, context),
        "ScrollPageUp" => crate::key_binding::bind(keys, ScrollPageUp, context),
        "ScrollPageDown" => crate::key_binding::bind(keys, ScrollPageDown, context),
        "LeaveCommit" => crate::key_binding::bind(keys, LeaveCommit, context),
        "CommentOnLines" => crate::key_binding::bind(keys, CommentOnLines, context),
        other => panic!("no diff pane action named {other}"),
    }
}

impl Render for DiffPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_width(cx);
        let body = match self.placeholder() {
            Some(message) => div()
                .flex_1()
                .px_3()
                .py_2()
                .text_color(theme::muted())
                .child(message)
                .into_any_element(),
            None => self.list(cx, self.padding_rows(window)),
        };
        let context = match self.mode {
            Mode::Working => CONTEXT,
            Mode::ReadOnly => CONTEXT_READ_ONLY,
        };
        div()
            .key_context(context)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &PrevFile, _, cx| this.step_stack_file(false, cx)))
            .on_action(cx.listener(|this, _: &NextFile, _, cx| this.step_stack_file(true, cx)))
            .on_action(cx.listener(|this, _: &OpenFileAtTop, _, cx| this.open_file_at_top(cx)))
            .on_action(cx.listener(|this, _: &ScrollLineUp, _, cx| this.scroll_rows(-1, cx)))
            .on_action(cx.listener(|this, _: &ScrollLineDown, _, cx| this.scroll_rows(1, cx)))
            .on_action(cx.listener(|this, _: &ScrollPageUp, _, cx| {
                let page = this.page_rows();
                this.scroll_rows(-page, cx);
            }))
            .on_action(cx.listener(|this, _: &ScrollPageDown, _, cx| {
                let page = this.page_rows();
                this.scroll_rows(page, cx);
            }))
            .on_action(cx.listener(|this, _: &LeaveCommit, _, cx| this.leave_commit(cx)))
            .on_action(cx.listener(|this, _: &NextChangedLine, _, cx| this.step_changed(true, cx)))
            .on_action(cx.listener(|this, _: &PrevChangedLine, _, cx| this.step_changed(false, cx)))
            .on_action(cx.listener(|this, _: &NextHunk, _, cx| this.step_hunk(true, cx)))
            .on_action(cx.listener(|this, _: &PrevHunk, _, cx| this.step_hunk(false, cx)))
            .on_action(cx.listener(|this, _: &ToggleLine, _, cx| this.toggle_at_cursor(cx)))
            .on_action(cx.listener(|this, _: &StageHunkUnderCursor, _, cx| {
                this.chunk_action_at_cursor(cx);
            }))
            .on_action(cx.listener(|this, _: &StageSelectedLines, _, cx| {
                this.apply_lines(Apply::Stage, cx);
            }))
            .on_action(cx.listener(|this, _: &UnstageSelectedLines, _, cx| {
                this.apply_lines(Apply::Unstage, cx);
            }))
            .on_action(cx.listener(|this, _: &ClearSelection, _, cx| this.escape(cx)))
            .on_action(cx.listener(|this, _: &ToggleVisual, _, cx| this.toggle_visual(cx)))
            .on_action(cx.listener(|this, _: &CommentOnLines, _, cx| this.comment_at_cursor(cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::editor())
            .text_color(theme::text())
            .font_family(theme::ui_font())
            .text_sm()
            .children(if self.mode == Mode::ReadOnly {
                Some(self.stack_header(cx))
            } else {
                self.file_header(cx)
            })
            .child(body)
            .children(self.warning_bar(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_binding_parses_and_is_bound_once() {
        assert_eq!(key_bindings().len(), WORKING_KEYS.len());
        assert_eq!(read_only_key_bindings().len(), COMMIT_KEYS.len());
        for binding in key_bindings().iter().chain(read_only_key_bindings().iter()) {
            assert_eq!(binding.keystrokes().len(), 1);
        }
        for table in [&WORKING_KEYS[..], &COMMIT_KEYS[..]] {
            let mut seen: Vec<&str> = table.iter().map(|row| row.keys).collect();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), table.len(), "a keystroke is listed twice");
        }
    }

    #[test]
    fn no_bare_letter_is_bound_in_a_diff_pane() {
        // A letter on its own would be typed by the user, or fire on one keystroke.
        for row in WORKING_KEYS.iter().chain(COMMIT_KEYS.iter()) {
            let letter = row.keys.rsplit('-').next().unwrap_or(row.keys);
            let is_letter = letter.len() == 1 && letter.chars().all(|c| c.is_ascii_alphabetic());
            assert!(
                !is_letter || row.keys.starts_with("secondary-shift-"),
                "{} is a letter without Ctrl or Cmd and Shift",
                row.keys
            );
        }
    }

    #[test]
    fn the_secondary_modifier_is_cmd_on_macos_and_ctrl_elsewhere() {
        assert_eq!(resolve_secondary("secondary-shift-n", true), "cmd-shift-n");
        assert_eq!(
            resolve_secondary("secondary-shift-n", false),
            "ctrl-shift-n"
        );
        assert_eq!(resolve_secondary("pagedown", true), "pagedown");
        for mac in [true, false] {
            for row in WORKING_KEYS.iter().chain(COMMIT_KEYS.iter()) {
                assert!(!resolve_secondary(row.keys, mac).contains("secondary"));
            }
        }
    }

    #[test]
    fn the_keys_of_each_context_are_unique_on_both_platforms() {
        for mac in [true, false] {
            for table in [&WORKING_KEYS[..], &COMMIT_KEYS[..]] {
                let mut seen: Vec<String> = table
                    .iter()
                    .map(|row| resolve_secondary(row.keys, mac))
                    .collect();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(seen.len(), table.len(), "mac: {mac}");
            }
        }
    }

    #[test]
    fn no_diff_key_is_a_registry_shortcut_on_macos() {
        // The registry's glyphs are macOS glyphs, ⌘ being the secondary modifier.
        // The commit's previous file is the one exception: ⇧⌘P is Push With Lease's
        // label. Nothing binds that label, and its key is not chosen yet.
        // The chunk actions are this pane's own: their label is the key bound here.
        // Comment on Lines is this pane's own too: its label is the key bound here.
        let registry: Vec<&str> = Action::ALL
            .iter()
            .filter(|action| {
                !matches!(
                    action,
                    Action::StageChunk | Action::UnstageChunk | Action::CommentOnLines
                )
            })
            .filter_map(|action| action.spec().shortcut)
            .collect();
        for row in WORKING_KEYS.iter().chain(COMMIT_KEYS.iter()) {
            if !row.keys.contains("secondary") {
                continue;
            }
            let glyph = mac_glyph(row.keys);
            if glyph == "⇧⌘P" && row.action == "PrevFile" {
                continue;
            }
            assert!(
                !registry.contains(&glyph.as_str()),
                "{glyph} is a registry shortcut"
            );
        }
    }

    #[test]
    fn the_commit_keys_are_the_listed_ones_and_no_vim_letter_is_bound() {
        assert_eq!(
            COMMIT_KEYS.iter().map(|row| row.keys).collect::<Vec<_>>(),
            [
                "secondary-shift-n",
                "secondary-shift-p",
                "secondary-shift-o",
                "up",
                "down",
                "pageup",
                "pagedown",
                "escape",
            ]
        );
        for row in COMMIT_KEYS {
            assert!(!matches!(row.keys, "j" | "k" | "h" | "l" | "n" | "p"));
        }
    }

    #[test]
    fn the_chunk_actions_show_the_key_they_are_bound_to() {
        // The palette and the menus show the registry's shortcut: it is the key bound here.
        let key = |action: &str| {
            WORKING_KEYS
                .iter()
                .find(|row| row.action == action)
                .map(|row| mac_glyph(row.keys))
        };
        assert_eq!(
            key("StageHunkUnderCursor").as_deref(),
            Action::StageChunk.spec().shortcut
        );
        assert_eq!(
            key("StageHunkUnderCursor").as_deref(),
            Action::UnstageChunk.spec().shortcut
        );
    }

    #[test]
    fn up_and_down_move_the_working_copy_cursor_by_changed_line() {
        let action = |keys: &str| {
            WORKING_KEYS
                .iter()
                .find(|row| row.keys == keys)
                .map(|row| row.action)
        };
        assert_eq!(action("up"), Some("PrevChangedLine"));
        assert_eq!(action("down"), Some("NextChangedLine"));
    }

    #[test]
    fn the_scroll_keys_are_each_bound_once_in_the_read_only_pane() {
        assert_eq!(
            read_only_key_bindings()
                .iter()
                .filter(|binding| binding.action().as_any().is::<ScrollLineUp>())
                .count(),
            1
        );
    }

    #[test]
    fn the_header_counts_show_lines_and_chunks_in_the_plural_and_singular() {
        assert_eq!(header_counts(0, 0, 0), "+0 −0");
        assert_eq!(header_counts(1, 1, 0), "+1 −0 · 1 chunk");
        assert_eq!(header_counts(2, 3, 4), "+3 −4 · 2 chunks");
    }

    #[test]
    fn chunk_actions_follow_the_side() {
        assert_eq!(chunk_toggle(Side::Unstaged), Action::StageChunk);
        assert_eq!(chunk_toggle(Side::Staged), Action::UnstageChunk);
        assert_eq!(chunk_label(Side::Staged), "Unstage Chunk");
    }
}
