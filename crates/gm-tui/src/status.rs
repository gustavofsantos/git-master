//! The Status screen's sections: the branch, then the untracked, unstaged and staged
//! files, the branch's commits, its changes against its base (Diff) and the stashes. A file
//! unfolds into its hunks and lines, laid out as the app's diff lays them out.

use std::collections::{BTreeSet, HashMap};

use gm_schema::{Change, StatusEntry};
use gm_view::diff_rows::{self, Cell, Row as DiffRow, SplitRow, SplitRows};

use crate::data::{FileData, Group, Repo};
use crate::icons;
use crate::nav::sections::Section;

/// How a line of the File screen differs from the last commit: what changed, and
/// whether the change is staged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Same,
    Changed { kind: LineChange, staged: bool },
}

/// What a change did at a line of the File screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineChange {
    /// The line is new.
    Added,
    /// The line replaces a removed one.
    Modified,
    /// The line itself was removed, as a diff shows it.
    Removed,
    /// Lines were removed right after this one.
    RemovedBelow,
    /// Lines were removed right before this one, at the top of the file.
    RemovedAbove,
}

/// What a row of Status is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Header {
        label: &'static str,
        text: String,
    },
    /// A line of the branch's description, under its head.
    Description(String),
    /// An image on the File screen, under its caption.
    Image(crate::images::ImageKey),
    /// A changed image in a diff: before on the left, after on the right.
    ImagePair {
        before: Option<crate::images::ImageKey>,
        after: Option<crate::images::ImageKey>,
    },
    Blank,
    Group {
        group: Group,
        count: usize,
    },
    File {
        group: Group,
        path: String,
        letter: char,
        counts: Option<(u32, u32)>,
    },
    /// A line of text in place of a file's diff: reading, an error, a notice.
    Note(String),
    Hunk {
        group: Group,
        path: String,
        hunk: usize,
    },
    /// A row of a file's diff, by its index in the file's `gm_view` rows.
    Line {
        group: Group,
        path: String,
        row: usize,
    },
    /// A row of a file's diff in the Split layout: its split row, and the `gm_view`
    /// rows of its old and new cells (a context line is the same row on both sides).
    Pair {
        group: Group,
        path: String,
        row: usize,
        old: Option<usize>,
        new: Option<usize>,
    },
    /// A row of the Merge screen, by its index in the layout.
    MergeRow(usize),
    /// The branch's own commits; `more` when there are more than were read.
    Commits {
        count: usize,
        more: bool,
    },
    /// A commit of the branch, by its index in `Repo::commits`.
    Commit {
        index: usize,
    },
    Stashes {
        count: usize,
    },
    /// A stash, by its index in `Repo::stashes`.
    Stash {
        index: usize,
    },
    /// A line of the File screen, by its index in `Repo::file`, and how it changed.
    FileLine {
        index: usize,
        mark: Mark,
    },
    /// A run of lines of the Blame screen that one commit last changed (or none, when they
    /// are not committed): indexes into `Repo::blame`, both ends inclusive.
    BlameRun {
        first: usize,
        last: usize,
    },
    /// A line of the Blame screen, by its index in `Repo::blame`.
    BlameLine {
        index: usize,
    },
    /// A commit of the History screen, by its index in `Repo::history`.
    HistoryCommit {
        index: usize,
    },
    /// On Status, how many review comments wait for the person, are open and are resolved;
    /// `Enter` opens the Review screen.
    ReviewSummary,
    /// A group of the Review screen: the threads that wait for the person, the open ones, the
    /// resolved ones.
    ReviewGroup {
        title: &'static str,
        count: usize,
    },
    /// A review thread's header: under the line it ends on, or `listed` on the Review screen.
    Thread {
        thread: u64,
        listed: bool,
    },
    /// The code a thread is on: as it is, or as it was written and what replaced it.
    Quote {
        thread: u64,
    },
    /// A thread's comment (`index` 0) or one of its replies (`index` 1 on).
    Message {
        thread: u64,
        index: usize,
    },
    /// A group of the Keys screen.
    KeyGroup {
        title: &'static str,
        count: usize,
    },
    /// A line of the Keys screen: the keys of an action and what it does.
    Binding {
        keys: String,
        description: &'static str,
    },
}

impl Item {
    /// The text `/` searches: what the row shows.
    pub fn text(&self, repo: &Repo) -> String {
        match self {
            Item::Header { label, text } => format!("{label} {text}"),
            Item::Group { group, .. } => group.title().to_owned(),
            Item::Image((path, _))
            | Item::ImagePair {
                after: Some((path, _)),
                ..
            }
            | Item::ImagePair {
                before: Some((path, _)),
                ..
            } => path.clone(),
            Item::File { path: text, .. } | Item::Description(text) | Item::Note(text) => {
                text.clone()
            }
            Item::Line { .. } | Item::Pair { .. } => {
                let Some((group, path, rows)) = self.diff_rows() else {
                    return String::new();
                };
                rows.iter()
                    .filter_map(|row| line_of(repo, group, path, *row))
                    .map(|line| line.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            Item::Commit { index } => repo
                .commits
                .as_ref()
                .and_then(|history| history.commits.get(*index))
                .map_or_default(|commit| format!("{} {}", commit.short, commit.subject)),
            Item::HistoryCommit { index } => repo
                .history
                .as_ref()
                .and_then(|list| list.commits.get(*index))
                .map_or_default(|commit| {
                    let refs: Vec<&str> = commit.refs.iter().map(|r| r.name.as_str()).collect();
                    format!("{} {} {}", commit.short, refs.join(" "), commit.subject)
                }),
            Item::KeyGroup { title, .. } | Item::ReviewGroup { title, .. } => (*title).to_owned(),
            Item::BlameRun { first, .. } => repo
                .blame
                .as_ref()
                .and_then(|(_, lines)| lines.get(*first))
                .map_or_default(|l| format!("{} {}", l.author, l.subject)),
            Item::BlameLine { index } => repo
                .blame
                .as_ref()
                .and_then(|(_, lines)| lines.get(*index))
                .map_or_default(|l| l.text.clone()),
            Item::FileLine { index, .. } => repo
                .file
                .as_ref()
                .and_then(|file| file.lines.get(*index))
                .cloned()
                .unwrap_or_default(),
            Item::Binding { keys, description } => format!("{keys} {description}"),
            Item::Thread { thread, .. } => {
                crate::review::find(repo, *thread).map_or_default(|placed| {
                    format!(
                        "#{thread} {} {}",
                        crate::review::place(placed),
                        placed.thread.body
                    )
                })
            }
            Item::Message { thread, index } => crate::review::find(repo, *thread)
                .and_then(|placed| match index {
                    0 => Some(placed.thread.body.clone()),
                    n => placed.thread.replies.get(n - 1).map(|r| r.body.clone()),
                })
                .unwrap_or_default(),
            Item::Stash { index } => repo
                .stashes
                .get(*index)
                .map_or_default(|stash| format!("stash@{{{}}} {}", stash.index, stash.message)),
            _ => String::new(),
        }
    }

    /// The file a row belongs to.
    pub fn file(&self) -> Option<(Group, &str)> {
        match self {
            Item::File { group, path, .. }
            | Item::Hunk { group, path, .. }
            | Item::Line { group, path, .. }
            | Item::Pair { group, path, .. } => Some((*group, path.as_str())),
            _ => None,
        }
    }

    /// The file and the `gm_view` diff rows a row holds: a line's one row, a pair's old and
    /// new (once when they are the same context line).
    pub fn diff_rows(&self) -> Option<(Group, &str, Vec<usize>)> {
        match self {
            Item::Line { group, path, row } => Some((*group, path.as_str(), vec![*row])),
            Item::Pair {
                group,
                path,
                old,
                new,
                ..
            } => {
                let mut rows: Vec<usize> = old.iter().chain(new).copied().collect();
                rows.dedup();
                Some((*group, path.as_str(), rows))
            }
            _ => None,
        }
    }

    /// The diff row that stands for a row: a line's, a pair's new line, else its old one.
    pub fn diff_row(&self) -> Option<(Group, &str, usize)> {
        match self {
            Item::Line { group, path, row } => Some((*group, path.as_str(), *row)),
            Item::Pair {
                group,
                path,
                old,
                new,
                ..
            } => Some((*group, path.as_str(), new.or(*old)?)),
            _ => None,
        }
    }
}

/// The diff line a `Line` row shows.
pub fn line_of<'a>(
    repo: &'a Repo,
    group: Group,
    path: &str,
    row: usize,
) -> Option<&'a gm_schema::DiffLine> {
    let file = repo.files.get(&(group, path.to_owned()))?;
    let DiffRow::Line {
        hunk_index,
        line_index,
        ..
    } = *file.rows.get(row)?
    else {
        return None;
    };
    file.diff
        .as_ref()?
        .hunks
        .get(hunk_index)?
        .lines
        .get(line_index)
}

fn change_letter(change: Change) -> char {
    match change {
        Change::Added => 'A',
        Change::Modified => 'M',
        Change::Deleted => 'D',
        Change::Renamed => 'R',
        Change::Copied => 'C',
        Change::TypeChanged => 'T',
    }
}

/// A file of a group: its path, its status letter and its added and deleted line counts.
pub type Listed = (String, char, Option<(u32, u32)>);

/// The files of `group` in the status or the branch's range, with letter and counts.
pub fn files_of(repo: &Repo, group: Group) -> Vec<Listed> {
    let counts = |side: &[gm_schema::LineCounts], path: &str| {
        side.iter()
            .find(|c| c.path == path)
            .map(|c| (c.added, c.deleted))
    };
    let status = |filter: &dyn Fn(&StatusEntry) -> Option<char>, side: &[gm_schema::LineCounts]| {
        repo.status
            .entries
            .iter()
            .filter_map(|entry| {
                Some((
                    entry.path.clone(),
                    filter(entry)?,
                    counts(side, &entry.path),
                ))
            })
            .collect::<Vec<_>>()
    };
    match group {
        Group::Untracked => status(&|e| e.untracked.then_some('?'), &[]),
        Group::Unstaged => status(
            &|e| {
                if e.conflicted {
                    Some('U')
                } else if e.untracked {
                    None
                } else {
                    e.unstaged.map(change_letter)
                }
            },
            &repo.stats.unstaged,
        ),
        Group::Staged => status(
            &|e| e.staged.filter(|_| !e.conflicted).map(change_letter),
            &repo.stats.staged,
        ),
        Group::Branch => repo
            .range
            .as_ref()
            .map_or_default(|range| commit_files(&range.files)),
        Group::Commit => repo
            .commit
            .as_ref()
            .map_or_default(|commit| commit_files(&commit.files)),
    }
}

fn commit_files(files: &[gm_schema::CommitFile]) -> Vec<Listed> {
    files
        .iter()
        .map(|f| {
            (
                f.path.clone(),
                change_letter(f.change),
                (!f.binary).then_some((f.added, f.deleted)),
            )
        })
        .collect()
}

/// The rows under an unfolded file: its hunks and lines.
pub fn file_children(
    repo: &Repo,
    group: Group,
    path: &str,
    file: Option<&FileData>,
    in_split: bool,
) -> Vec<Section<Item>> {
    let id = |kind: &str, rest: String| format!("{kind}/{group:?}/{path}/{rest}");
    let note = |text: &str| {
        vec![Section::leaf(
            id("note", String::new()),
            Item::Note(text.to_owned()),
        )]
    };
    if path.ends_with('/') {
        return note("An untracked folder: its files are listed one by one once it is staged.");
    }
    let Some(file) = file else {
        return note("Reading the diff…");
    };
    if let Some(error) = &file.error {
        return note(error);
    }
    let Some(diff) = &file.diff else {
        return note("Reading the diff…");
    };
    if diff.binary {
        if crate::images::is_image(path) {
            let (before, after) = crate::images::pair(repo, group, path, diff.old_path.as_deref());
            return vec![Section::leaf(
                id("image", String::new()),
                Item::ImagePair { before, after },
            )];
        }
        return note("Binary file: its contents are not shown.");
    }
    if diff.hunks.is_empty() {
        return note("No text changes: a rename or a mode change only.");
    }
    let diffs = file.diffs(group.side());
    let split = diff_rows::split_rows(diffs, group.side());
    let lines = line_rows(file);
    let count = if in_split {
        split.rows.len()
    } else {
        file.rows.len()
    };
    let mut top: Vec<Section<Item>> = Vec::new();
    let mut hunks: Vec<Section<Item>> = Vec::new();
    for row in 0..count {
        let laid = if in_split {
            split_entry(&split, &lines, group, path, row)
        } else {
            unified_entry(file, group, path, row)
        };
        let section = match laid {
            Some(Laid::Hunk(hunk)) => {
                hunks.push(Section::with(
                    id("hunk", hunk.to_string()),
                    Item::Hunk {
                        group,
                        path: path.to_owned(),
                        hunk,
                    },
                    Vec::new(),
                ));
                continue;
            }
            Some(Laid::Row(kind, item)) => Section::leaf(id(kind, row.to_string()), item),
            None => continue,
        };
        match hunks.last_mut() {
            Some(hunk) => hunk.children.push(section),
            None => top.push(section),
        }
    }
    top.extend(hunks);
    top
}

/// A diff row of a file's listing: the hunk it opens, or its row's kind and item.
enum Laid {
    Hunk(usize),
    Row(&'static str, Item),
}

/// The `gm_view` row of each line of a file, by hunk and line index.
fn line_rows(file: &FileData) -> HashMap<(usize, usize), usize> {
    file.rows
        .iter()
        .enumerate()
        .filter_map(|(row, kind)| match *kind {
            DiffRow::Line {
                hunk_index,
                line_index,
                ..
            } => Some(((hunk_index, line_index), row)),
            _ => None,
        })
        .collect()
}

fn unified_entry(file: &FileData, group: Group, path: &str, row: usize) -> Option<Laid> {
    Some(match file.rows.get(row)? {
        DiffRow::HunkHeader { hunk_index, .. } => Laid::Hunk(*hunk_index),
        _ => Laid::Row(
            "line",
            Item::Line {
                group,
                path: path.to_owned(),
                row,
            },
        ),
    })
}

/// Split row `row`: a pair holds the unified rows of its two cells.
fn split_entry(
    split: &SplitRows,
    lines: &HashMap<(usize, usize), usize>,
    group: Group,
    path: &str,
    row: usize,
) -> Option<Laid> {
    let cell_row = |cell: Option<Cell>| {
        let (_, hunk, line) = cell?.key;
        lines.get(&(hunk, line)).copied()
    };
    match *split.rows.get(row)? {
        SplitRow::HunkHeader { hunk_index, .. } => Some(Laid::Hunk(hunk_index)),
        SplitRow::Pair { old, new } => Some(Laid::Row(
            "pair",
            Item::Pair {
                group,
                path: path.to_owned(),
                row,
                old: cell_row(old),
                new: cell_row(new),
            },
        )),
        SplitRow::Banner(_) => None,
    }
}

/// The lines about the branch: its head, its upstream and its base.
fn headers(repo: &Repo) -> Vec<Section<Item>> {
    let branch = &repo.status.branch;
    let mut out = vec![Section::leaf(
        "head",
        Item::Header {
            label: "Head:",
            text: format!(
                "{} {}  {}",
                icons::BRANCH,
                branch.head.as_deref().unwrap_or("(detached)"),
                branch
                    .oid
                    .as_deref()
                    .map_or("no commit yet", |oid| &oid[..oid.len().min(7)])
            ),
        },
    )];
    // The description shows only when the branch has one, each of its lines a row.
    if let Some((_, text)) = repo
        .description
        .as_ref()
        .filter(|(name, _)| branch.head.as_ref() == Some(name))
    {
        for (at, line) in text.lines().enumerate() {
            out.push(Section::leaf(
                format!("description/{at}"),
                Item::Description(line.to_owned()),
            ));
        }
    }
    if let Some(upstream) = &branch.upstream {
        out.push(Section::leaf(
            "merge",
            Item::Header {
                label: "Merge:",
                text: format!(
                    "{} {upstream}  {}{} {}{}",
                    icons::BRANCH,
                    icons::AHEAD,
                    branch.ahead,
                    icons::BEHIND,
                    branch.behind
                ),
            },
        ));
    }
    let base = match (&repo.range, &repo.range_error) {
        (Some(range), _) => format!("{} {}", icons::BRANCH, range.from_name),
        (None, Some(reason)) => reason
            .split(". ")
            .next()
            .unwrap_or(reason)
            .trim_end_matches('.')
            .to_owned(),
        (None, None) => "reading…".to_owned(),
    };
    out.push(Section::leaf(
        "base",
        Item::Header {
            label: "Base:",
            text: base,
        },
    ));
    out.push(Section::leaf("blank", Item::Blank));

    out
}

/// The Status screen's sections for what the repository holds now.
/// `split` lays the diffs out in Split.
pub fn sections(repo: &Repo, split: bool) -> Vec<Section<Item>> {
    let mut out = headers(repo);
    // The review comments, when one is not resolved: a row that opens the Review screen.
    let (waiting, open, _) = crate::review::counts(repo);
    if waiting + open > 0 {
        let at = out.len() - 1;
        out.insert(at, Section::leaf("review", Item::ReviewSummary));
    }
    let mut any = false;
    for group in [Group::Untracked, Group::Unstaged, Group::Staged] {
        if let Some(section) = group_section(repo, group, split) {
            any = true;
            out.push(section);
        }
    }
    if !any {
        out.push(Section::leaf(
            "clean",
            Item::Note("Nothing to commit: the working tree is clean.".to_owned()),
        ));
    }
    out.extend(commits(repo));
    out.extend(branch_diff(repo, split));
    out.extend(stashes(repo));
    out
}

/// The files the branch changed against its base, each with its status; folded until the
/// person unfolds it, since the working tree's groups above are what Status is mostly for.
fn branch_diff(repo: &Repo, split: bool) -> Option<Section<Item>> {
    let mut section = group_section(repo, Group::Branch, split)?.folded();
    let more = repo.range.as_ref().map_or(0, |range| range.more_files);
    if more > 0 {
        if let Item::Group { count, .. } = &mut section.item {
            *count += more;
        }
        section.children.push(Section::leaf(
            "branch/more",
            Item::Note(format!("{more} more files are not listed.")),
        ));
    }
    Some(section)
}

/// A group of files and what unfolds under them; `None` when it has no file.
fn group_section(repo: &Repo, group: Group, split: bool) -> Option<Section<Item>> {
    let files = files_of(repo, group);
    if files.is_empty() {
        return None;
    }
    let children = files
        .into_iter()
        .map(|(path, letter, counts)| {
            let file = repo.files.get(&(group, path.clone()));
            Section::with(
                format!("file/{group:?}/{path}"),
                Item::File {
                    group,
                    path: path.clone(),
                    letter,
                    counts,
                },
                file_children(repo, group, &path, file, split),
            )
            .folded()
        })
        .collect::<Vec<_>>();
    Some(Section::with(
        format!("group/{group:?}"),
        Item::Group {
            group,
            count: children.len(),
        },
        children,
    ))
}

/// The commits on the branch that are not on its base.
fn commits(repo: &Repo) -> Option<Section<Item>> {
    let history = repo.commits.as_ref()?;
    if history.commits.is_empty() {
        return None;
    }
    let children = (0..history.commits.len())
        .map(|index| Section::leaf(format!("commit/{index}"), Item::Commit { index }))
        .collect::<Vec<_>>();
    Some(Section::with(
        "commits",
        Item::Commits {
            count: children.len(),
            more: history.more,
        },
        children,
    ))
}

/// The stashes, newest first.
fn stashes(repo: &Repo) -> Option<Section<Item>> {
    if repo.stashes.is_empty() {
        return None;
    }
    let children = (0..repo.stashes.len())
        .map(|index| Section::leaf(format!("stash/{index}"), Item::Stash { index }))
        .collect();
    Some(Section::with(
        "stashes",
        Item::Stashes {
            count: repo.stashes.len(),
        },
        children,
    ))
}

/// The files Status shows unfolded, by group and path: the ones whose diff must be read.
pub fn unfolded_files(open: &BTreeSet<String>) -> Vec<(Group, String)> {
    open.iter()
        .filter_map(|id| {
            let rest = id.strip_prefix("file/")?;
            let (group, path) = rest.split_once('/')?;
            let group = match group {
                "Untracked" => Group::Untracked,
                "Unstaged" => Group::Unstaged,
                "Staged" => Group::Staged,
                "Branch" => Group::Branch,
                "Commit" => Group::Commit,
                _ => return None,
            };
            Some((group, path.to_owned()))
        })
        .collect()
}
