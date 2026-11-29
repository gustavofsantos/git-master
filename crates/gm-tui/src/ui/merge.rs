//! The Merge screen's state and actions (D277): the two sides of a conflicted file over its
//! Result, resolved conflict by conflict. The picks, the counter, Apply and the recorded
//! resolution are `gm_view::conflict::ResolverState`, shared with the app; the rows that keep
//! the three panes aligned are `gm_view::merge_rows`. This file holds what the companion adds:
//! the screen's tree of rows, the actions, and the reads and writes through the engine.

use std::collections::HashMap;

use gm_core::conflict::{Resolution, Segment};
use gm_schema::{CommandKind, Event};
use gm_view::conflict::ResolverState;
use gm_view::merge_rows::{self, MergeLayout, PaneWidths};

use super::{App, Pending, Request, Screen, View};
use crate::data::{ColorJob, ColorTarget, LineColors, MergePane, split_colors};
use crate::draw::wrap_rows;
use crate::nav::sections::Section;
use crate::status::{self, Item};

/// Where the Merge screen's columns go: the widths of the panes for a screen `total`
/// columns wide, the last column being the scroll bar's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    /// The left side.
    pub left: usize,
    /// The right side, after a one-column separator.
    pub right: usize,
    /// The Result, across the whole body.
    pub result: usize,
}

impl Columns {
    /// The columns of a screen `total` columns wide.
    pub fn of(total: usize) -> Self {
        let body = total.saturating_sub(1);
        let left = body.saturating_sub(1) / 2;
        Self {
            left,
            right: body.saturating_sub(1) - left,
            result: body,
        }
    }

    /// The columns each pane has for text: one is the mark of the selected conflict.
    pub fn text(self) -> PaneWidths {
        let room = |columns: usize| columns.saturating_sub(1).max(1);
        PaneWidths {
            left: room(self.left),
            right: room(self.right),
            result: room(self.result),
        }
    }
}

/// How many terminal rows `text` takes in `width` columns when long lines wrap.
fn wrapped_rows(text: &str, width: usize) -> usize {
    let chars: Vec<char> = text.replace('\t', "    ").chars().collect();
    wrap_rows(&chars, width).len().max(1)
}

/// The Merge screen of one conflicted file.
#[derive(Debug)]
pub struct Merge {
    pub state: ResolverState,
    pub layout: MergeLayout,
    /// What the layout was built for; `None` once a pick changed the Result.
    built_for: Option<(Columns, bool)>,
    /// The text each pane's colors were asked for, and the colors that came back.
    colored_text: [Option<String>; 3],
    colors: [HashMap<(usize, usize), LineColors>; 3],
}

impl Merge {
    pub fn new(state: ResolverState) -> Self {
        Self {
            state,
            layout: MergeLayout::default(),
            built_for: None,
            colored_text: [None, None, None],
            colors: [HashMap::new(), HashMap::new(), HashMap::new()],
        }
    }

    /// The colors of line `line` of `pane`, when they came back.
    pub fn colors(&self, pane: MergePane, line: usize) -> Option<&LineColors> {
        self.colors[pane.index()].get(&(line, 0))
    }

    /// Takes the colors of a finished job, unless the pane's text changed since: a late answer
    /// would paint the newer text with the older offsets.
    pub fn take_colors(
        &mut self,
        pane: MergePane,
        job: &ColorJob,
        spans: &[gm_schema::HighlightSpan],
    ) -> bool {
        if self.colored_text[pane.index()].as_deref() != Some(job.text.as_str()) {
            return false;
        }
        self.colors[pane.index()] = split_colors(job, spans);
        true
    }

    /// The conflict `index` as its hunk, in file order.
    fn hunk(&self, index: usize) -> Option<&gm_core::conflict::Hunk> {
        self.state
            .segments()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Conflict(hunk) => Some(hunk),
                Segment::Text(_) => None,
            })
            .nth(index)
    }

    /// What the editor starts with for conflict `index`: its chosen text, or both sides
    /// between conflict markers while it has no choice.
    pub fn edit_text(&self, index: usize) -> Option<String> {
        let hunk = self.hunk(index)?;
        if let Some(chosen) = merge_rows::chosen_text(hunk) {
            return Some(chosen);
        }
        let label = |marker: &str, label: &str| {
            if label.is_empty() {
                format!("{marker}\n")
            } else {
                format!("{marker} {label}\n")
            }
        };
        Some(format!(
            "{}{}{}{}{}",
            label("<<<<<<<", &hunk.left_label),
            hunk.left,
            "=======\n",
            hunk.right,
            label(">>>>>>>", &hunk.right_label),
        ))
    }

    /// The text conflict `index` takes from what the editor saved, ending in a line ending so
    /// the next shared line stays on its own line; `None` when it still has a conflict marker
    /// or a stray one.
    fn edited_text(&self, index: usize, saved: &str) -> Option<String> {
        let hunk = self.hunk(index)?;
        match gm_core::conflict::parse(saved) {
            Ok(doc) if doc.conflict_count() == 0 => {}
            _ => return None,
        }
        let mut text = saved.to_owned();
        if !text.is_empty() && !text.ends_with('\n') && !hunk.close_eol.is_empty() {
            text.push_str(&hunk.eol);
        }
        Some(text)
    }

    /// The jobs that color the panes whose text changed since they were last asked for.
    fn color_jobs(&mut self) -> Vec<ColorJob> {
        let path = self.state.path().to_owned();
        let mut jobs = Vec::new();
        for pane in MergePane::ALL {
            let lines = match pane {
                MergePane::Left => &self.layout.lines.left,
                MergePane::Right => &self.layout.lines.right,
                MergePane::Result => &self.layout.lines.result,
            };
            let mut job = ColorJob::new(ColorTarget::Merge(pane), &path);
            for (index, line) in lines.iter().enumerate() {
                job.push(Some((index, 0)), line);
            }
            if self.colored_text[pane.index()].as_deref() == Some(job.text.as_str()) {
                continue;
            }
            self.colored_text[pane.index()] = Some(job.text.clone());
            self.colors[pane.index()].clear();
            jobs.extend(job.finish());
        }
        jobs
    }

    /// The conflict under the cursor row `row`, or `None` on a shared row.
    pub fn conflict_at(&self, row: usize) -> Option<usize> {
        self.layout.conflict_at_row(row)
    }

    /// Lays the rows out again for `columns` when something changed, and gives `view` one
    /// row for each. The cursor stays on its conflict, at the same offset in it.
    fn relayout(&mut self, view: &mut View, columns: Columns, wrap: bool) -> Vec<ColorJob> {
        if self.built_for == Some((columns, wrap)) {
            return Vec::new();
        }
        let cursor = view.tree.cursor_index().unwrap_or(0);
        let anchor = self
            .layout
            .conflict_at_row(cursor)
            .and_then(|c| Some((c, cursor - self.layout.first_row_of(c)?)));
        let counter: &dyn Fn(&str, usize) -> usize = if wrap { &wrapped_rows } else { &|_, _| 1 };
        self.layout = merge_rows::layout(self.state.segments(), columns.text(), counter);
        let rows = (0..self.layout.rows.len())
            .map(|row| Section::leaf(format!("row/{row}"), Item::MergeRow(row)))
            .collect();
        view.tree.set(rows);
        let at = match anchor.and_then(|(c, offset)| Some((self.layout.rows_of(c)?, offset))) {
            Some((rows, offset)) => rows.start + offset.min(rows.len().saturating_sub(1)),
            None => cursor,
        };
        view.tree
            .move_to(at.min(self.layout.rows.len().saturating_sub(1)));
        self.built_for = Some((columns, wrap));
        self.color_jobs()
    }

    /// The Result changed: the next draw lays the rows out again.
    fn changed(&mut self) {
        self.built_for = None;
    }
}

/// What a read of a conflicted file is for, kept from the moment it is asked until its
/// answer: where to go next when this file cannot be shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergeRead {
    pub path: String,
    /// The conflicted files still to try, in order.
    pub queue: Vec<String>,
    /// The files that could not be shown, with why.
    pub skipped: Vec<(String, String)>,
    /// A Merge screen is on the stack and the answer replaces it.
    pub replace: bool,
    /// The file is read again after its recorded resolution was forgotten.
    pub reread: bool,
}

const OUTSIDE: &str = "Resolve it outside the companion.";

impl App {
    /// The Merge screen on top of the stack.
    pub(crate) fn merge(&self) -> Option<&Merge> {
        match self.stack.top() {
            Screen::Merge { merge, .. } => Some(merge),
            _ => None,
        }
    }

    fn merge_mut(&mut self) -> Option<&mut Merge> {
        match self.stack.top_mut() {
            Screen::Merge { merge, .. } => Some(merge),
            _ => None,
        }
    }

    /// Lays the top Merge screen's rows out for a screen `width` columns wide.
    pub(crate) fn merge_fit(&mut self, width: usize) {
        let wrap = self.wraps();
        if let Screen::Merge { view, merge } = self.stack.top_mut() {
            let jobs = merge.relayout(view, Columns::of(width), wrap);
            self.color_jobs.extend(jobs);
        }
    }

    /// The conflicted files of Status, in the order it lists them.
    fn conflicted_files(&self) -> Vec<String> {
        status::files_of(&self.repo, super::Group::Unstaged)
            .into_iter()
            .filter(|(_, letter, _)| *letter == 'U')
            .map(|(path, ..)| path)
            .collect()
    }

    /// The conflicted files after `path`, then those before it, never `path` itself.
    fn conflicted_after(&self, path: &str) -> Vec<String> {
        let all = self.conflicted_files();
        let at = all.iter().position(|p| p == path).map_or(0, |at| at + 1);
        let (before, after) = all.split_at(at.min(all.len()));
        after
            .iter()
            .chain(before)
            .filter(|p| *p != path)
            .cloned()
            .collect()
    }

    /// The conflicted file under the cursor of Status, when the merge screen is available.
    pub(super) fn merge_target(&self) -> Option<String> {
        if !self.merge_available() || !matches!(self.stack.top(), Screen::Status(_)) {
            return None;
        }
        match &self.tree().current()?.item {
            Item::File {
                letter: 'U', path, ..
            } => Some(path.clone()),
            _ => None,
        }
    }

    /// Reads the first file of `queue` for the merge screen; the others wait for its answer.
    fn merge_read(
        &mut self,
        mut queue: Vec<String>,
        skipped: Vec<(String, String)>,
        replace: bool,
    ) {
        if queue.is_empty() {
            return;
        }
        let path = queue.remove(0);
        self.merge_reading = Some(MergeRead {
            path: path.clone(),
            queue,
            skipped,
            replace,
            reread: false,
        });
        self.commands.push(CommandKind::ReadConflict { path });
    }

    /// `Enter` on a conflicted file of Status, or the menu's entry: open the Merge screen.
    pub(super) fn merge_open(&mut self) {
        if let Some(path) = self.merge_target() {
            self.merge_read(vec![path], Vec::new(), false);
        }
    }

    /// The pending read the engine's operation `kind` is, with what was kept for it.
    pub(super) fn merge_pending(&mut self, path: &str) -> Pending {
        let reading = self.merge_reading.take().unwrap_or_else(|| MergeRead {
            path: path.to_owned(),
            ..MergeRead::default()
        });
        Pending::ConflictRead(Box::new(reading))
    }

    /// The engine answered a read of a conflicted file.
    pub(super) fn merge_answer(&mut self, read: &MergeRead, answer: &gm_schema::ConflictFileRead) {
        let state = if read.reread {
            ResolverState::reread_after_forget(answer)
        } else {
            ResolverState::new(answer)
        };
        if !state.is_readable() {
            let why = "its conflict text has a stray marker that cannot be read.";
            self.merge_failed(read, why);
            return;
        }
        if read.replace || read.reread {
            self.close_screens("merge/");
        }
        let note = skipped_note(&read.skipped);
        self.stack.open(Screen::Merge {
            view: View::default(),
            merge: Box::new(Merge::new(state)),
        });
        self.merge_fit(usize::from(self.width).min(1000));
        if let Some(note) = note {
            self.notice = Some(note);
        }
    }

    /// A conflicted file cannot be shown: go on to the next one, or say so.
    pub(super) fn merge_failed(&mut self, read: &MergeRead, reason: &str) {
        let mut skipped = read.skipped.clone();
        skipped.push((read.path.clone(), reason.trim().to_owned()));
        if !read.queue.is_empty() {
            self.merge_read(read.queue.clone(), skipped, read.replace);
            return;
        }
        if read.replace || read.reread {
            self.close_screens("merge/");
        }
        self.notice = skipped_note(&skipped);
    }

    /// The conflicts still unresolved, by their 1-based numbers.
    fn unresolved(&self) -> Vec<usize> {
        let Some(merge) = self.merge() else {
            return Vec::new();
        };
        merge
            .state
            .segments()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Conflict(hunk) => Some(hunk.resolution.is_none()),
                Segment::Text(_) => None,
            })
            .enumerate()
            .filter(|(_, open)| *open)
            .map(|(index, _)| index + 1)
            .collect()
    }

    /// The conflict under the cursor, or a note that there is none.
    fn merge_current(&mut self) -> Option<usize> {
        let row = self.tree().cursor_index().unwrap_or(0);
        let found = self.merge().and_then(|merge| merge.conflict_at(row));
        if found.is_none() {
            self.notice = Some("No conflict under the cursor; ] c goes to one.".to_owned());
        }
        found
    }

    /// Runs a `merge.*` action.
    pub(super) fn merge_action(&mut self, name: &str) {
        match name {
            "merge.open" => self.merge_open(),
            "merge.left" | "merge.right" | "merge.both" | "merge.clear" => {
                let Some(index) = self.merge_current() else {
                    return;
                };
                let resolution = match name {
                    "merge.left" => Some(Resolution::Left),
                    "merge.right" => Some(Resolution::Right),
                    "merge.both" => Some(Resolution::Both),
                    _ => None,
                };
                if let Some(merge) = self.merge_mut() {
                    match resolution {
                        Some(resolution) => merge.state.choose(index, resolution),
                        None => merge.state.clear(index),
                    }
                    merge.changed();
                    self.notice = merge.state.applied_note().map(str::to_owned);
                }
                self.merge_fit(usize::from(self.width).min(1000));
            }
            "merge.apply" => self.merge_apply(),
            "merge.edit" => self.merge_edit(),
            "merge.review" => {
                if let Some(merge) = self.merge_mut() {
                    if merge.state.recorded_banner().is_some() {
                        merge.state.use_recorded();
                        merge.changed();
                    } else {
                        self.notice = Some("The file has no recorded resolution.".to_owned());
                    }
                }
                self.merge_fit(usize::from(self.width).min(1000));
            }
            "merge.forget" => {
                let Some(path) = self.merge().and_then(|m| m.state.forget_request()) else {
                    self.notice = Some("The file has no recorded resolution.".to_owned());
                    return;
                };
                self.commands
                    .push(CommandKind::ForgetRecordedResolution { path });
            }
            "merge.next_file" => {
                let Some(path) = self.merge().map(|m| m.state.path().to_owned()) else {
                    return;
                };
                let queue = self.conflicted_after(&path);
                if queue.is_empty() {
                    self.notice = Some("No other conflicted file.".to_owned());
                } else {
                    self.merge_read(queue, Vec::new(), true);
                }
            }
            _ => {}
        }
    }

    /// `] c` and `[ c` on the Merge screen: the next or previous unresolved conflict, by its
    /// first row, wrapping around.
    pub(super) fn merge_jump(&mut self, forward: bool) {
        let row = self.tree().cursor_index().unwrap_or(0);
        let Some(merge) = self.merge() else {
            return;
        };
        let firsts: Vec<(usize, usize)> = self
            .unresolved()
            .into_iter()
            .filter_map(|number| Some((number - 1, merge.layout.first_row_of(number - 1)?)))
            .collect();
        let pick = if forward {
            firsts
                .iter()
                .find(|(_, first)| *first > row)
                .or(firsts.first())
        } else {
            firsts
                .iter()
                .rev()
                .find(|(_, first)| *first < row)
                .or(firsts.last())
        };
        let Some(&(index, first)) = pick else {
            self.notice = Some("Every conflict is resolved.".to_owned());
            return;
        };
        if let Some(merge) = self.merge_mut() {
            merge.state.select(index);
        }
        self.tree_mut().move_to(first);
    }

    /// `Space m e`: ask the loop to write the conflict under the cursor in the editor.
    fn merge_edit(&mut self) {
        let Some(index) = self.merge_current() else {
            return;
        };
        let Some(merge) = self.merge() else {
            return;
        };
        let Some(text) = merge.edit_text(index) else {
            return;
        };
        let path = merge.state.path().to_owned();
        self.requests
            .push(Request::EditConflict { path, index, text });
    }

    /// What the editor saved for conflict `index` of `path`: the conflict takes it as its
    /// text, unless it still has a conflict marker, which leaves the conflict as it was.
    pub(crate) fn conflict_edited(&mut self, path: &str, index: usize, saved: &str) {
        let Some(merge) = self.merge_mut() else {
            return;
        };
        if merge.state.path() != path {
            return;
        }
        let Some(text) = merge.edited_text(index, saved) else {
            self.notice = Some(
                "The text still has conflict markers, so the conflict stays unresolved.".to_owned(),
            );
            return;
        };
        merge.state.choose(index, Resolution::Custom(text));
        merge.changed();
        self.merge_fit(usize::from(self.width).min(1000));
        self.notice = Some(format!("Conflict {} written.", index + 1));
    }

    /// Apply: send the Result, or say which conflicts are left.
    fn merge_apply(&mut self) {
        let left = self.unresolved();
        let Some(path) = self.merge().map(|m| m.state.path().to_owned()) else {
            return;
        };
        let queue = self.conflicted_after(&path);
        let Some(merge) = self.merge_mut() else {
            return;
        };
        match merge.state.apply() {
            Some((path, text, origins)) => {
                self.merge_applying = Some(queue);
                self.commands.push(CommandKind::ResolveConflict {
                    path,
                    text,
                    origins,
                });
            }
            None if !left.is_empty() => {
                let numbers: Vec<String> = left.iter().map(ToString::to_string).collect();
                self.notice = Some(format!(
                    "Unresolved {}: {}. ] c goes to the next.",
                    if left.len() == 1 {
                        "conflict"
                    } else {
                        "conflicts"
                    },
                    numbers.join(", ")
                ));
            }
            None => self.notice = merge.state.applied_note().map(str::to_owned),
        }
    }

    /// The engine staged the file: open the next conflicted one, or go back to Status.
    pub(super) fn merge_resolved(&mut self, path: &str, event: &Event, queue: &[String]) {
        if let Some(merge) = self.merge_mut() {
            merge.state.on_event(event);
        }
        let still = self.conflicted_files();
        let queue: Vec<String> = queue
            .iter()
            .filter(|p| still.contains(p) && *p != path)
            .cloned()
            .collect();
        if queue.is_empty() {
            self.close_screens("merge/");
            self.notice = Some(format!(
                "Resolved and staged {path}. No conflicted file is left."
            ));
        } else {
            self.merge_read(queue, Vec::new(), true);
        }
    }

    /// The recorded resolution was forgotten: read the file again.
    pub(super) fn merge_forgotten(&mut self, path: &str, event: &Event) {
        if let Some(merge) = self.merge_mut() {
            merge.state.on_event(event);
        }
        self.merge_reading = Some(MergeRead {
            path: path.to_owned(),
            reread: true,
            ..MergeRead::default()
        });
        self.commands.push(CommandKind::ReadConflict {
            path: path.to_owned(),
        });
    }
}

/// The note for the files that could not be shown.
fn skipped_note(skipped: &[(String, String)]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let files: Vec<String> = skipped
        .iter()
        .map(|(path, why)| format!("{path}: {}", why.trim_end_matches('.')))
        .collect();
    Some(format!("Skipped {}. {OUTSIDE}", files.join("; ")))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Instant;

    use gm_schema::{
        BranchInfo, Change, ConflictFileRead, ConflictOperation, ConflictSide, HunkOrigin,
        OperationId, OperationState, RecordedResolution, RepoStatus, StatusEntry,
    };

    use super::*;
    use crate::ui::tests::key;

    pub(crate) const TWO: &str = "top\n<<<<<<< main\nleft one\n=======\nright one\n>>>>>>> feature/x\nmiddle\n<<<<<<< main\nleft two\n=======\nright two\n>>>>>>> feature/x\nend\n";
    const THREE: &str = "<<<<<<< main\na-left\n=======\na-right\n>>>>>>> x\n<<<<<<< main\nb-left\n=======\nb-right\n>>>>>>> x\n<<<<<<< main\nc-left\n=======\nc-right\n>>>>>>> x\n";

    pub(crate) fn entry(path: &str, conflicted: bool) -> StatusEntry {
        StatusEntry {
            path: path.to_owned(),
            orig_path: None,
            staged: None,
            unstaged: Some(Change::Modified),
            untracked: false,
            conflicted,
            submodule: None,
        }
    }

    pub(crate) fn status(entries: Vec<StatusEntry>) -> RepoStatus {
        RepoStatus {
            root: "/repo".to_owned(),
            branch: BranchInfo {
                head: Some("feature".to_owned()),
                oid: Some("a41f9c2aaaa".to_owned()),
                ..BranchInfo::default()
            },
            entries,
        }
    }

    pub(crate) fn app_with(paths: &[&str], flag: bool) -> App {
        let mut entries: Vec<StatusEntry> = paths.iter().map(|p| entry(p, true)).collect();
        entries.push(entry("plain.rs", false));
        let mut app = App::new(status(entries));
        if flag {
            app.features = gm_schema::FeatureSet::all();
        }
        app.take_commands();
        app
    }

    pub(crate) fn side(branch: &str, role: &str, subject: &str) -> ConflictSide {
        ConflictSide {
            branch: branch.into(),
            role: role.into(),
            subject: subject.into(),
        }
    }

    pub(crate) fn read(path: &str, text: &str) -> ConflictFileRead {
        ConflictFileRead {
            path: path.into(),
            operation: ConflictOperation::Merge,
            left: side("main", "current branch", "Add the parser"),
            right: side("feature/x", "merged branch", "Rewrite the parser"),
            text: text.into(),
            has_base: false,
            recorded: None,
        }
    }

    /// Moves the cursor of Status to the file `path`.
    pub(crate) fn goto(app: &mut App, path: &str) {
        for _ in 0..30 {
            if matches!(app.tree().current().map(|s| &s.item),
                Some(Item::File { path: p, .. }) if p == path)
            {
                return;
            }
            key(app, "j", Instant::now());
        }
        panic!("{path} is not on Status");
    }

    pub(crate) fn read_commands(app: &mut App) -> Vec<String> {
        app.take_commands()
            .into_iter()
            .filter_map(|kind| match kind {
                CommandKind::ReadConflict { path } => Some(path),
                _ => None,
            })
            .collect()
    }

    /// Sends the `ReadConflict` the app asked for and answers it with `answer`.
    pub(crate) fn answer_read(app: &mut App, id: u64, answer: ConflictFileRead) {
        let kind = CommandKind::ReadConflict {
            path: answer.path.clone(),
        };
        app.sent(OperationId(id), &kind);
        app.apply(&Event::ConflictRead {
            id: OperationId(id),
            read: answer,
        });
        app.apply(&Event::OperationChanged {
            id: OperationId(id),
            state: OperationState::Done,
            detail: None,
        });
    }

    pub(crate) fn open(app: &mut App, path: &str, text: &str) {
        goto(app, path);
        key(app, "<cr>", Instant::now());
        assert_eq!(read_commands(app), [path]);
        answer_read(app, 1, read(path, text));
        assert!(app.merge().is_some(), "the merge screen is open");
    }

    pub(crate) fn counter(app: &App) -> String {
        app.merge().unwrap().state.counter_label()
    }

    pub(crate) fn pick(app: &mut App, keys: &str) {
        key(app, keys, Instant::now());
    }

    #[test]
    fn enter_on_a_conflicted_file_opens_nothing_when_the_flag_is_off() {
        let mut app = app_with(&["a.rs"], false);
        goto(&mut app, "a.rs");
        key(&mut app, "<cr>", Instant::now());
        assert!(read_commands(&mut app).is_empty());
        assert!(app.merge().is_none());
        assert_eq!(app.stack.depth(), 1);
    }

    #[test]
    fn enter_on_a_conflicted_file_reads_it_and_the_answer_opens_the_screen() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        assert!(counter(&app).starts_with("0 of 2"), "{}", counter(&app));
        assert_eq!(app.stack.trail().last().unwrap(), "merge/a.rs");
    }

    #[test]
    fn enter_on_a_file_that_is_not_conflicted_does_not_read_a_conflict() {
        let mut app = app_with(&["a.rs"], true);
        goto(&mut app, "plain.rs");
        key(&mut app, "<cr>", Instant::now());
        assert!(read_commands(&mut app).is_empty());
        assert!(app.merge().is_none());
    }

    #[test]
    fn a_pick_counts_and_clear_takes_it_back() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        pick(&mut app, "<space> m r");
        assert!(counter(&app).starts_with("1 of 2"), "{}", counter(&app));
        pick(&mut app, "<space> m x");
        assert!(counter(&app).starts_with("0 of 2"), "{}", counter(&app));
    }

    #[test]
    fn next_unresolved_goes_to_the_first_conflict_from_the_top_then_to_the_next() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        let firsts: Vec<usize> = (0..2)
            .map(|c| app.merge().unwrap().layout.first_row_of(c).unwrap())
            .collect();
        assert_eq!(app.tree().cursor_index(), Some(0));
        pick(&mut app, "] c");
        assert_eq!(app.tree().cursor_index(), Some(firsts[0]));
        pick(&mut app, "<space> m l");
        pick(&mut app, "[ c");
        assert_eq!(
            app.tree().cursor_index(),
            Some(firsts[1]),
            "the only unresolved conflict, wrapping"
        );
        pick(&mut app, "] c");
        assert_eq!(app.tree().cursor_index(), Some(firsts[1]));
    }

    #[test]
    fn a_pick_on_a_shared_row_changes_nothing_and_says_so() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "<space> m r");
        assert!(counter(&app).starts_with("0 of 2"));
        let note = app.notice.clone().unwrap();
        assert!(note.contains("No conflict under the cursor"), "{note}");
        assert!(note.contains("] c"), "{note}");
    }

    fn apply_all(app: &mut App, keys: &str) -> Vec<CommandKind> {
        pick(app, "] c");
        pick(app, keys);
        pick(app, "] c");
        pick(app, keys);
        pick(app, "<space> m a");
        app.take_commands()
    }

    #[test]
    fn apply_with_conflicts_left_sends_nothing_and_names_them() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", THREE);
        pick(&mut app, "<space> m l");
        pick(&mut app, "<space> m a");
        assert!(app.take_commands().is_empty());
        let note = app.notice.clone().unwrap();
        assert!(note.contains("2, 3"), "{note}");
    }

    #[test]
    fn apply_sends_the_result_and_one_human_origin_per_conflict() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        let sent = apply_all(&mut app, "<space> m l");
        let resolve = sent
            .iter()
            .find_map(|kind| match kind {
                CommandKind::ResolveConflict {
                    path,
                    text,
                    origins,
                } => Some((path.clone(), text.clone(), origins.clone())),
                _ => None,
            })
            .expect("a ResolveConflict");
        assert_eq!(resolve.0, "a.rs");
        assert_eq!(resolve.1, "top\nleft one\nmiddle\nleft two\nend\n");
        assert_eq!(resolve.2, [HunkOrigin::Human, HunkOrigin::Human]);
    }

    #[test]
    fn an_engine_refusal_keeps_the_screen_and_its_picks_and_shows_the_reason() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        let sent = apply_all(&mut app, "<space> m r");
        let kind = sent
            .into_iter()
            .find(|k| matches!(k, CommandKind::ResolveConflict { .. }))
            .unwrap();
        app.sent(OperationId(9), &kind);
        app.apply(&Event::OperationChanged {
            id: OperationId(9),
            state: OperationState::Failed,
            detail: Some("the file changed under us".to_owned()),
        });
        assert!(app.merge().is_some());
        assert!(counter(&app).starts_with("2 of 2"));
        assert!(
            app.notice
                .clone()
                .unwrap()
                .contains("the file changed under us")
        );
    }

    #[test]
    fn a_recorded_text_applied_after_review_sends_the_rerere_origin() {
        let mut app = app_with(&["a.rs"], true);
        goto(&mut app, "a.rs");
        key(&mut app, "<cr>", Instant::now());
        read_commands(&mut app);
        let mut answer = read("a.rs", TWO);
        answer.recorded = Some(RecordedResolution {
            text: "top\nrecorded\nmiddle\nrecorded\nend\n".to_owned(),
        });
        answer_read(&mut app, 1, answer);
        pick(&mut app, "<space> m R");
        pick(&mut app, "<space> m a");
        let origins = app
            .take_commands()
            .into_iter()
            .find_map(|kind| match kind {
                CommandKind::ResolveConflict { origins, .. } => Some(origins),
                _ => None,
            })
            .expect("a ResolveConflict");
        assert_eq!(origins, [HunkOrigin::Rerere]);
    }

    /// Applies the open file and answers the engine as it does: status, then resolved.
    fn finish(app: &mut App, still: &[&str]) -> Vec<String> {
        let sent = apply_all(app, "<space> m l");
        let kind = sent
            .into_iter()
            .find(|k| matches!(k, CommandKind::ResolveConflict { .. }))
            .unwrap();
        app.sent(OperationId(20), &kind);
        let entries = still.iter().map(|p| entry(p, true)).collect();
        app.apply(&Event::StatusLoaded {
            id: OperationId(20),
            status: status(entries),
        });
        app.take_commands();
        app.apply(&Event::ConflictResolved {
            id: OperationId(20),
            path: "a.rs".into(),
        });
        read_commands(app)
    }

    #[test]
    fn after_apply_the_next_conflicted_file_opens() {
        let mut app = app_with(&["a.rs", "b.rs"], true);
        open(&mut app, "a.rs", TWO);
        assert_eq!(finish(&mut app, &["b.rs"]), ["b.rs"]);
        answer_read(&mut app, 21, read("b.rs", TWO));
        assert_eq!(app.stack.trail().last().unwrap(), "merge/b.rs");
        assert_eq!(app.stack.depth(), 2, "it replaced the first merge screen");
    }

    #[test]
    fn after_the_last_apply_the_stack_is_back_on_status() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        assert!(finish(&mut app, &[]).is_empty());
        assert_eq!(app.stack.depth(), 1);
        assert!(app.merge().is_none());
    }

    #[test]
    fn next_file_opens_the_next_conflicted_file_without_applying() {
        let mut app = app_with(&["a.rs", "b.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] f");
        let sent = app.take_commands();
        assert!(
            !sent
                .iter()
                .any(|k| matches!(k, CommandKind::ResolveConflict { .. }))
        );
        assert!(matches!(&sent[..], [CommandKind::ReadConflict { path }] if path == "b.rs"));
    }

    #[test]
    fn a_conflict_the_engine_refuses_keeps_status_and_shows_the_reason() {
        let mut app = app_with(&["a.rs"], true);
        goto(&mut app, "a.rs");
        key(&mut app, "<cr>", Instant::now());
        let kind = app.take_commands().remove(0);
        app.sent(OperationId(5), &kind);
        app.apply(&Event::OperationChanged {
            id: OperationId(5),
            state: OperationState::Failed,
            detail: Some("a.rs was deleted on one side".to_owned()),
        });
        assert_eq!(app.stack.depth(), 1);
        let note = app.notice.clone().unwrap();
        assert!(note.contains("a.rs was deleted on one side"), "{note}");
        assert!(note.contains("outside the companion"), "{note}");
    }

    #[test]
    fn a_text_with_a_stray_marker_keeps_status_and_says_to_resolve_it_outside() {
        let mut app = app_with(&["a.rs"], true);
        goto(&mut app, "a.rs");
        key(&mut app, "<cr>", Instant::now());
        read_commands(&mut app);
        answer_read(
            &mut app,
            1,
            read("a.rs", "one\n<<<<<<< main\nx\n=======\ny\n"),
        );
        assert_eq!(app.stack.depth(), 1);
        assert!(
            app.notice
                .clone()
                .unwrap()
                .contains("outside the companion")
        );
    }

    #[test]
    fn moving_on_skips_a_refused_file_names_it_and_opens_the_one_after() {
        let mut app = app_with(&["a.rs", "b.rs", "c.rs"], true);
        open(&mut app, "a.rs", TWO);
        let queue = finish(&mut app, &["b.rs", "c.rs"]);
        assert_eq!(queue, ["b.rs"]);
        let kind = CommandKind::ReadConflict {
            path: "b.rs".into(),
        };
        app.sent(OperationId(30), &kind);
        app.apply(&Event::OperationChanged {
            id: OperationId(30),
            state: OperationState::Failed,
            detail: Some("binary".to_owned()),
        });
        assert_eq!(read_commands(&mut app), ["c.rs"]);
        answer_read(&mut app, 31, read("c.rs", TWO));
        assert_eq!(app.stack.trail().last().unwrap(), "merge/c.rs");
        let note = app.notice.clone().unwrap();
        assert!(note.contains("b.rs"), "{note}");
    }

    #[test]
    fn back_returns_to_status_as_it_was() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        let on = app.stack.root().view().tree.cursor_index();
        pick(&mut app, "q");
        assert_eq!(app.stack.depth(), 1);
        assert_eq!(app.stack.root().view().tree.cursor_index(), on);
    }

    #[test]
    fn the_side_titles_name_the_role_and_never_ours_or_theirs() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        let state = &app.merge().unwrap().state;
        for side in [
            gm_view::conflict::Side::Left,
            gm_view::conflict::Side::Right,
        ] {
            let title = format!("{} {}", state.side_title(side), state.side_subtitle(side));
            assert!(
                !title.contains("ours") && !title.contains("theirs"),
                "{title}"
            );
        }
    }

    fn requested_edit(app: &mut App) -> (usize, String) {
        app.take_requests()
            .into_iter()
            .find_map(|request| match request {
                Request::EditConflict { index, text, .. } => Some((index, text)),
                _ => None,
            })
            .expect("an EditConflict request")
    }

    #[test]
    fn editing_an_unresolved_conflict_offers_both_sides_between_markers() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        pick(&mut app, "<space> m e");
        let (index, text) = requested_edit(&mut app);
        assert_eq!(index, 0);
        assert_eq!(
            text,
            "<<<<<<< main\nleft one\n=======\nright one\n>>>>>>> feature/x\n"
        );
    }

    #[test]
    fn editing_a_picked_conflict_offers_its_choice() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        pick(&mut app, "<space> m r");
        pick(&mut app, "<space> m e");
        assert_eq!(requested_edit(&mut app).1, "right one\n");
    }

    #[test]
    fn editing_on_a_shared_row_asks_for_nothing() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "<space> m e");
        assert!(app.take_requests().is_empty());
        assert!(
            app.notice
                .clone()
                .unwrap()
                .contains("No conflict under the cursor")
        );
    }

    #[test]
    fn text_saved_with_a_marker_leaves_the_conflict_unresolved_and_says_why() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        for saved in [
            "<<<<<<< main\nleft one\n=======\nright one\n>>>>>>> feature/x\n",
            "a\n=======\nb\n",
        ] {
            app.notice = None;
            app.conflict_edited("a.rs", 0, saved);
            assert!(counter(&app).starts_with("0 of 2"), "{}", counter(&app));
            assert!(app.notice.clone().unwrap().contains("conflict markers"));
        }
    }

    #[test]
    fn text_saved_without_markers_resolves_the_conflict_as_the_engineers() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        app.conflict_edited("a.rs", 0, "my own\ntext\n");
        assert!(counter(&app).starts_with("1 of 2"));
        let state = &app.merge().unwrap().state;
        assert_eq!(state.origins()[0], HunkOrigin::Human);
        assert!(state.result_text().contains("top\nmy own\ntext\nmiddle"));
    }

    #[test]
    fn text_saved_without_a_final_newline_keeps_the_next_line_on_its_own_line() {
        let mut app = app_with(&["a.rs"], true);
        open(&mut app, "a.rs", TWO);
        pick(&mut app, "] c");
        app.conflict_edited("a.rs", 0, "merged");
        assert!(
            app.merge()
                .unwrap()
                .state
                .result_text()
                .contains("top\nmerged\nmiddle")
        );
        let rows = &app.merge().unwrap().layout.lines.result;
        assert!(rows.contains(&"merged".to_owned()) && rows.contains(&"middle".to_owned()));
    }
}
