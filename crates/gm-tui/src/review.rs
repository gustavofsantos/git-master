//! Review comments in the companion (terminal-companion.md, "Review"): which threads wait for the
//! person, what changed since the last read, and the sections that show them: under the lines
//! they are on, on the Review screen, and one at a time on the Comment screen.

use std::collections::HashSet;

use gm_schema::{LineKind, PlacedThread, ReviewPlacement, ReviewStatus};

use crate::data::{Group, Repo};
use crate::nav::sections::Section;
use crate::status::{Item, line_of};

use gm_view::review::is_agent;
pub use gm_view::review::{Turn, place, state_word, turn, who};

/// What agents did since `old` was read, for the hint line: the latest thing, and how many more.
/// What the person wrote is not news.
pub fn news(old: &[PlacedThread], new: &[PlacedThread]) -> Option<String> {
    let mut said: Vec<String> = Vec::new();
    for placed in new {
        let thread = &placed.thread;
        let before = old.iter().find(|o| o.thread.id == thread.id);
        let seen = before.map_or(0, |b| b.thread.replies.len());
        let fresh = thread.replies.get(seen..).unwrap_or_default();
        let id = thread.id;
        let line = match (before, fresh.iter().rev().find(|r| is_agent(&r.author))) {
            (None, _) if is_agent(&thread.author) => {
                format!(
                    "{} commented #{id} · {}",
                    who(&thread.author),
                    place(placed)
                )
            }
            (_, Some(reply)) if thread.status == ReviewStatus::Handled => {
                format!("{} handled #{id} · {}", who(&reply.author), place(placed))
            }
            (_, Some(reply)) => {
                format!(
                    "{} replied on #{id} · {}",
                    who(&reply.author),
                    place(placed)
                )
            }
            _ => continue,
        };
        said.push(line);
    }
    let last = said.pop()?;
    Some(match said.len() {
        0 => format!("{last}."),
        more => format!("{last} and {more} more."),
    })
}

/// The threads of a screen, in the order the Review screen lists them: by file, then by line,
/// outdated last, then by id.
fn ordered(repo: &Repo) -> Vec<&PlacedThread> {
    gm_view::review::ordered(&repo.review)
}

/// The threads that wait for the person, in the Review screen's order.
pub fn waiting(repo: &Repo) -> Vec<u64> {
    ordered(repo)
        .into_iter()
        .filter(|placed| turn(placed) == Turn::Waiting)
        .map(|placed| placed.thread.id)
        .collect()
}

/// How many threads wait, are open and are resolved.
pub fn counts(repo: &Repo) -> (usize, usize, usize) {
    gm_view::review::counts(&repo.review)
}

pub fn find(repo: &Repo, id: u64) -> Option<&PlacedThread> {
    gm_view::review::find(&repo.review, id)
}

/// The working tree's file, line number and text that a row shows, when the row is a line of
/// the working tree as it is: a line of the File screen, a new line of an unstaged or untracked
/// diff, a new line of the staged diff of a file with nothing unstaged, a new line of the
/// branch's diff of a file with no change at all. Other diffs show lines that are not, or not
/// yet, in the working tree, so no comment is shown or written on them.
pub fn worktree_line<'a>(repo: &'a Repo, item: &'a Item) -> Option<(&'a str, u32, &'a str)> {
    if let Item::FileLine { index, .. } = item {
        let file = repo.file.as_ref()?;
        let text = file.lines.get(*index)?;
        return Some((file.path.as_str(), u32::try_from(index + 1).ok()?, text));
    }
    let (group, path, row) = match item {
        Item::Line { group, path, row }
        | Item::Pair {
            group,
            path,
            new: Some(row),
            ..
        } => (*group, path.as_str(), *row),
        _ => return None,
    };
    let entry = repo.status.entries.iter().find(|e| e.path == path);
    let in_worktree = match group {
        Group::Untracked | Group::Unstaged => true,
        Group::Staged => entry.is_none_or(|e| e.unstaged.is_none()),
        Group::Branch => entry.is_none(),
        Group::Commit => false,
    };
    if !in_worktree {
        return None;
    }
    let line = line_of(repo, group, path, row)?;
    if line.kind == LineKind::Removed {
        return None;
    }
    Some((path, line.new_no?, line.text.as_str()))
}

/// The threads shown on a line: those whose lines hold `line` of `path`, resolved ones only when
/// `resolved` is on.
pub fn on_line<'a, 'p>(
    repo: &'a Repo,
    path: &'p str,
    line: u32,
    resolved: bool,
) -> impl Iterator<Item = &'a PlacedThread> + use<'a, 'p> {
    gm_view::review::on_line(&repo.review, path, line, resolved)
}

/// Puts each thread's section right under the line it ends on, wherever that line is among
/// `sections` (a File screen's lines, or a diff's under its hunks). `resolved` shows the resolved
/// ones too, folded.
pub fn attach(repo: &Repo, sections: &mut Vec<Section<Item>>, resolved: bool) {
    // Every line of every diff passes here on each rebuild: only the files that have threads
    // are looked at more closely.
    let paths: HashSet<&str> = repo
        .review
        .iter()
        .map(|placed| placed.thread.anchor.path.as_str())
        .collect();
    if !paths.is_empty() {
        attach_in(repo, sections, resolved, &paths);
    }
}

fn attach_in(
    repo: &Repo,
    sections: &mut Vec<Section<Item>>,
    resolved: bool,
    paths: &HashSet<&str>,
) {
    let mut out = Vec::with_capacity(sections.len());
    for mut section in std::mem::take(sections) {
        attach_in(repo, &mut section.children, resolved, paths);
        let path = match &section.item {
            Item::FileLine { .. } => repo.file.as_ref().map(|file| file.path.as_str()),
            item => item.file().map(|(_, path)| path),
        };
        let threads = if path.is_some_and(|path| paths.contains(path)) {
            worktree_line(repo, &section.item).map_or_else(Vec::new, |(path, line, text)| {
                gm_view::review::ending_on(&repo.review, path, line, text, resolved)
            })
        } else {
            Vec::new()
        };
        let prefix = format!("{}/", section.id);
        out.push(section);
        out.extend(
            threads
                .into_iter()
                .map(|placed| thread_section(placed, &prefix, false)),
        );
    }
    *sections = out;
}

/// The section of a thread: its header, then the code it is on (when it is `listed` on the
/// Review screen, or when its lines changed or are gone), then the comment and each reply.
/// Listed and resolved threads start folded.
pub fn thread_section(placed: &PlacedThread, prefix: &str, listed: bool) -> Section<Item> {
    let thread = placed.thread.id;
    let id = format!("{prefix}thread/{thread}");
    let mut children = Vec::new();
    if listed || !is_at(placed) {
        children.push(Section::leaf(format!("{id}/code"), Item::Quote { thread }));
    }
    for index in 0..=placed.thread.replies.len() {
        children.push(Section::leaf(
            format!("{id}/m/{index}"),
            Item::Message { thread, index },
        ));
    }
    let section = Section::with(id, Item::Thread { thread, listed }, children);
    if listed || placed.thread.status == ReviewStatus::Resolved {
        section.folded()
    } else {
        section
    }
}

fn is_at(placed: &PlacedThread) -> bool {
    matches!(placed.placement, ReviewPlacement::At { .. })
}

/// The Review screen: the threads that wait for the person, the open ones and the resolved
/// ones, each group listing its threads folded.
pub fn screen(repo: &Repo) -> Vec<Section<Item>> {
    if repo.review.is_empty() {
        return vec![Section::leaf(
            "empty",
            Item::Note(
                "No review comments. Select lines and press Space r c to write one.".to_owned(),
            ),
        )];
    }
    let threads = ordered(repo);
    [Turn::Waiting, Turn::Open, Turn::Resolved]
        .into_iter()
        .filter_map(|wanted| {
            let children: Vec<Section<Item>> = threads
                .iter()
                .filter(|placed| turn(placed) == wanted)
                .map(|placed| thread_section(placed, "", true))
                .collect();
            if children.is_empty() {
                return None;
            }
            let group = Section::with(
                format!("turn/{wanted:?}"),
                Item::ReviewGroup {
                    title: wanted.title(),
                    count: children.len(),
                },
                children,
            );
            Some(if wanted == Turn::Resolved {
                group.folded()
            } else {
                group
            })
        })
        .collect()
}

/// The Comment screen: one thread, whole, with the code it is on, under a line that says where it
/// is among those that wait.
pub fn comment_screen(repo: &Repo, id: u64) -> Vec<Section<Item>> {
    let Some(placed) = find(repo, id) else {
        return vec![Section::leaf(
            "gone",
            Item::Note(format!("Comment #{id} is gone.")),
        )];
    };
    let waiting = waiting(repo);
    let at = match waiting.iter().position(|w| *w == id) {
        Some(at) => format!("{} of {} waiting for you", at + 1, waiting.len()),
        None if waiting.is_empty() => "Nothing else waits for you".to_owned(),
        None => format!("{} waiting for you", waiting.len()),
    };
    let mut section = thread_section(placed, "", false);
    // The code is always shown here, and nothing starts folded.
    if !section
        .children
        .iter()
        .any(|child| matches!(child.item, Item::Quote { .. }))
    {
        section.children.insert(
            0,
            Section::leaf(format!("{}/code", section.id), Item::Quote { thread: id }),
        );
    }
    section.starts_folded = false;
    vec![
        Section::leaf(
            "where",
            Item::Header {
                label: "Review:",
                text: at,
            },
        ),
        Section::leaf("blank", Item::Blank),
        section,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_schema::{ReviewAnchor, ReviewReply, ReviewThread};

    pub(crate) fn placed(id: u64, status: ReviewStatus, replies: &[&str]) -> PlacedThread {
        PlacedThread {
            thread: ReviewThread {
                id,
                anchor: ReviewAnchor {
                    path: "src/a.rs".into(),
                    start_line: 2,
                    end_line: 2,
                    lines: vec!["    one();".into()],
                    before: Vec::new(),
                    after: Vec::new(),
                    commit: None,
                    branch: None,
                },
                status,
                author: "human".into(),
                body: "Why one?".into(),
                created_at: 0,
                replies: replies
                    .iter()
                    .map(|author| ReviewReply {
                        author: (*author).into(),
                        body: "ok".into(),
                        created_at: 0,
                    })
                    .collect(),
                severity: None,
            },
            placement: ReviewPlacement::At { start: 2, end: 2 },
            now: vec!["    one();".into()],
        }
    }

    #[test]
    fn the_news_is_what_agents_did_and_never_the_persons_own_words() {
        let before = vec![
            placed(1, ReviewStatus::Open, &[]),
            placed(2, ReviewStatus::Open, &[]),
        ];
        let mut after = vec![
            placed(1, ReviewStatus::Handled, &["agent:claude"]),
            placed(2, ReviewStatus::Open, &["human"]),
        ];
        assert_eq!(
            news(&before, &after).as_deref(),
            Some("claude handled #1 · src/a.rs:2.")
        );
        let mut own = placed(3, ReviewStatus::Open, &[]);
        own.thread.author = "agent:codex".into();
        after.push(own);
        assert_eq!(
            news(&before, &after).as_deref(),
            Some("codex commented #3 · src/a.rs:2 and 1 more.")
        );
        assert_eq!(news(&after, &after), None);
    }
}
